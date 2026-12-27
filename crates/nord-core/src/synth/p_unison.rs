//! Unison on the firmware stage waves (opt-in `--synth-stage-unison`, OQ22,
//! `docs/research/synth-stage-unison.md`). The lane phases across notes are in `lane_phases.rs`.
//!
//! The ARM writes Unison into the oscillator P block as two pending words: `a` (the weights of the
//! two output lanes, and the gain) and `b` (the detune of the lanes and of a second oscillator).
//! With `a = b = Unison` the captured rows (`data/synth-p-words.csv`) equal the words the LLE
//! holds after factory programs loaded (`fw_wave_words.rs`). A single-oscillator stage then plays
//! as up to two oscillators on two lanes; MULTI and SUPER read the same words as [`StageWords`].

use std::sync::OnceLock;

use super::p_stage_words::StageWords;
use super::p_words::{words_of_type, PWords};

const WORDS_CSV: &str = include_str!("../../../../docs/research/data/synth-p-words.csv");

/// The lanes and oscillators of a single-oscillator stage under one Unison setting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnisonMix {
    /// Frequency ratio `[oscillator][lane]`: `P[-32 + 2 osc + lane]`.
    pub ratios: [[f32; 2]; 2],
    /// Weight of a lane's own signal at its output `[oscillator][lane]`: `P[-16 + 4 osc + lane]`.
    pub own: [[f32; 2]; 2],
    /// Weight of the other lane's signal `[oscillator][lane]`: `P[-13 + 4 osc - lane]`.
    pub cross: [[f32; 2]; 2],
    /// `P[16]` of this setting over `P[16]` of Unison 0.
    pub gain: f32,
}

impl UnisonMix {
    fn from_words(w: &PWords, base_gain: f32) -> UnisonMix {
        let at = |i: i32, idle: f32| w.get(i).unwrap_or(idle);
        let mut m = UnisonMix {
            ratios: [[1.0; 2]; 2],
            own: [[0.0; 2]; 2],
            cross: [[0.0; 2]; 2],
            gain: w.gain() / base_gain,
        };
        for osc in 0..2 {
            for lane in 0..2 {
                let (o, l) = (osc as i32, lane as i32);
                m.ratios[osc][lane] = at(-32 + 2 * o + l, 1.0);
                m.own[osc][lane] = at(-16 + 4 * o + l, 0.0);
                m.cross[osc][lane] = at(-13 + 4 * o - l, 0.0);
            }
        }
        m
    }

    /// True when the second oscillator reaches an output.
    pub fn second_oscillator(&self) -> bool {
        self.own[1] != [0.0; 2] || self.cross[1] != [0.0; 2]
    }

    /// Left (lane x) and right (lane y) of the lane signals `s[2 osc + lane]`.
    pub fn mix(&self, s: [f32; 4]) -> (f32, f32) {
        let lane = |i: usize| {
            (0..2)
                .map(|o| self.own[o][i] * s[2 * o + i] + self.cross[o][i] * s[2 * o + 1 - i])
                .sum::<f32>()
                * self.gain
        };
        (lane(0), lane(1))
    }
}

/// The words of a stage type under Unison 0..=3.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StageUnison {
    /// Lane mix of the single-oscillator stages.
    pub mix: [UnisonMix; 4],
    /// Words of the MULTI and SUPER stages.
    pub words: [StageWords; 4],
}

/// One row of the capture with Unison on (`a` or `b` above 0).
struct UnisonRow {
    t: usize,
    a: u8,
    b: u8,
    index: i32,
    bits: u32,
}

/// The Unison rows of the capture, in file order. Parsed once for the whole table build: a
/// scan of the text per type and setting took about 40 ms of the first `SynthLayer::new`.
fn unison_rows() -> Vec<UnisonRow> {
    let parse = |line: &str| {
        let mut f = line.split(',');
        let t = f.next()?.parse().ok()?;
        let a: u8 = f.next()?.parse().ok()?;
        let b: u8 = f.next()?.parse().ok()?;
        if a == 0 && b == 0 {
            return None;
        }
        let index = f.nth(1)?.parse().ok()?;
        let bits = u32::from_str_radix(f.next()?.strip_prefix("0x")?, 16).ok()?;
        Some(UnisonRow {
            t,
            a,
            b,
            index,
            bits,
        })
    };
    WORDS_CSV.lines().filter_map(parse).collect()
}

/// The base rows of a type with the `a = unison` and `b = unison` rows laid over them.
fn words_under(rows: &[UnisonRow], t: usize, unison: u8) -> Option<PWords> {
    let mut w = words_of_type(t)?.clone();
    if unison > 0 {
        for r in rows {
            if r.t == t && ((r.a == unison && r.b == 0) || (r.a == 0 && r.b == unison)) {
                w.set(r.index, r.bits);
            }
        }
    }
    Some(w)
}

fn build(rows: &[UnisonRow], t: usize) -> Option<StageUnison> {
    let all = [
        words_under(rows, t, 0)?,
        words_under(rows, t, 1)?,
        words_under(rows, t, 2)?,
        words_under(rows, t, 3)?,
    ];
    let base = all[0].gain();
    if base <= 0.0 {
        return None;
    }
    Some(StageUnison {
        mix: std::array::from_fn(|u| UnisonMix::from_words(&all[u], base)),
        words: std::array::from_fn(|u| StageWords::from_words(&all[u])),
    })
}

/// The Unison words of a stage type. The table is parsed on first use: call it at program load,
/// not from the audio thread.
pub fn stage_unison(t: usize) -> Option<StageUnison> {
    static T: OnceLock<Vec<Option<StageUnison>>> = OnceLock::new();
    T.get_or_init(|| {
        let rows = unison_rows();
        (0..super::p_words::type_count())
            .map(|t| build(&rows, t))
            .collect()
    })
    .get(t)
    .copied()
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::super::fw_wave_words::WaveWords;
    use super::super::p_words::type_of;
    use super::*;

    #[test]
    fn the_saw_mix_equals_the_words_the_lle_holds() {
        // the wave stage writer is the same ARM unison writer (`wave-lle-p-words.md`)
        let saw = stage_unison(type_of(0, 2).unwrap()).unwrap();
        for u in 0..4u8 {
            let (m, lle) = (saw.mix[usize::from(u)], WaveWords::for_unison(u));
            assert_eq!(m.ratios, lle.ratios, "ratios at {u}");
            assert_eq!([m.own[0][0], m.own[1][0]], lle.own, "own at {u}");
            assert_eq!([m.cross[0][0], m.cross[1][0]], lle.cross, "cross at {u}");
            assert!((m.gain - lle.gain / 0.25).abs() < 1e-6, "gain at {u}");
        }
    }

    /// The words the line-prefix scan of the capture gave before the rows were parsed once.
    fn scanned(t: usize, unison: u8) -> Vec<Option<u32>> {
        let mut w = words_of_type(t).unwrap().clone();
        if unison > 0 {
            let (a, b) = (format!("{t},{unison},0,"), format!("{t},0,{unison},"));
            for line in WORDS_CSV.lines() {
                if line.starts_with(&a) || line.starts_with(&b) {
                    let f: Vec<&str> = line.split(',').collect();
                    let bits = u32::from_str_radix(f[5].trim_start_matches("0x"), 16).unwrap();
                    w.set(f[4].parse().unwrap(), bits);
                }
            }
        }
        all_words(&w)
    }

    /// Every word of the block, over more than the range a stage reads.
    fn all_words(w: &PWords) -> Vec<Option<u32>> {
        (-64..192).map(|i| w.get(i).map(f32::to_bits)).collect()
    }

    #[test]
    fn the_parsed_rows_give_the_words_of_a_scan_of_the_capture() {
        let rows = unison_rows();
        let mut types = 0;
        for t in 0..super::super::p_words::type_count() {
            if words_of_type(t).is_none() {
                continue;
            }
            types += 1;
            for u in 0..4 {
                let got = words_under(&rows, t, u).unwrap();
                assert_eq!(all_words(&got), scanned(t, u), "type {t} unison {u}");
            }
        }
        assert!(types > 20, "{types}");
    }

    #[test]
    fn unison_zero_is_one_oscillator_and_two_or_more_add_the_second() {
        let saw = stage_unison(type_of(0, 2).unwrap()).unwrap();
        assert_eq!(saw.mix[0].mix([0.5, 0.5, 0.9, 0.9]), (0.5, 0.5));
        assert!(!saw.mix[1].second_oscillator());
        assert!(saw.mix[2].second_oscillator() && saw.mix[3].second_oscillator());
        // lane y reaches the left output through the cross weight
        assert!(saw.mix[1].mix([0.0, 1.0, 0.0, 0.0]).0 > 0.3);
    }

    #[test]
    fn multi_and_super_take_their_own_rows() {
        let multi = stage_unison(type_of(5, 0).unwrap()).unwrap();
        assert!(multi.words[3].ratios[0][0] > multi.words[0].ratios[0][0]);
        let sup = stage_unison(type_of(6, 2).unwrap()).unwrap();
        assert_ne!(sup.words[3].own, sup.words[0].own);
        assert_eq!(sup.words[3].ratios, sup.words[0].ratios);
    }

    #[test]
    fn the_unison_knob_changes_a_stage_wave_only_with_the_flag() {
        let render = |flag, unison| {
            let mut s = crate::synth::SynthLayer::new(48_000.0);
            s.chain = crate::synth::SynthChain::FirmwareStrip;
            s.osc_mode = crate::synth::SynthOscMode::Analog;
            s.strip_stage = crate::synth::FwStage::from_category_wave(3, 2); // Shape Square
            s.stage_unison_words = stage_unison(type_of(3, 2).unwrap());
            s.stage_unison = flag;
            s.unison = unison;
            s.note_on(60, 100);
            (0..24_000).map(|_| s.render_frame()).collect::<Vec<_>>()
        };
        assert_eq!(render(false, 0), render(false, 3));
        assert_eq!(render(true, 0), render(false, 0));
        assert_ne!(render(true, 3), render(false, 3));
    }

    #[test]
    fn noise_lanes_are_independent_under_unison() {
        let render = |category, wave, unison| {
            let mut s = crate::synth::SynthLayer::new(48_000.0);
            s.chain = crate::synth::SynthChain::FirmwareStrip;
            s.osc_mode = crate::synth::SynthOscMode::Analog;
            s.strip_stage = crate::synth::FwStage::from_category_wave(category, wave);
            s.stage_unison_words = stage_unison(type_of(category, wave).unwrap());
            s.stage_unison = true;
            s.unison = unison;
            s.note_on(60, 100);
            (0..48_000).map(|_| s.render_frame()).collect::<Vec<_>>()
        };
        let sum = |x: &[[f32; 2]], f: fn(&[f32; 2]) -> f32| x.iter().map(f).sum::<f32>();
        let corr = |x: &[[f32; 2]]| {
            let (ll, rr) = (sum(x, |f| f[0] * f[0]), sum(x, |f| f[1] * f[1]));
            sum(x, |f| f[0] * f[1]) / (ll * rr).sqrt()
        };
        let level = |x: &[[f32; 2]]| 10.0 * sum(x, |f| f[0] * f[0]).log10();
        for (category, wave) in [(0, 6), (7, 0)] {
            // white noise and MISC pink
            let off = render(category, wave, 0);
            assert!(corr(&off) > 0.999, "{category},{wave}");
            for unison in [1, 3] {
                let on = render(category, wave, unison);
                // two independent lanes through cos / sin of pi / 8: correlation sin(pi / 4)
                let c = corr(&on);
                assert!((c - 0.707).abs() < 0.06, "{category},{wave} {unison}: {c}");
                assert!(
                    (level(&on) - level(&off)).abs() < 0.7,
                    "{category},{wave} {unison}"
                );
            }
        }
    }

    #[test]
    fn multi_and_super_widen_only_with_the_flag() {
        use crate::synth::p_stage_words::StageWords;
        use crate::synth::{FwStage, PTable, SynthChain, SynthLayer, SynthOscMode};
        for (category, wave, stage) in [
            (5, 0, FwStage::Multi),
            (6, 0, FwStage::Super),
            (6, 1, FwStage::Super1),
            (6, 2, FwStage::Super24(2)),
        ] {
            let render = |flag, unison| {
                let mut s = SynthLayer::new(48_000.0);
                s.chain = SynthChain::FirmwareStrip;
                s.osc_mode = SynthOscMode::Analog;
                s.strip_stage = Some(stage);
                s.p_table = Some(PTable::FITTED);
                s.stage_words = StageWords::for_wave(category, wave);
                s.stage_unison_words = stage_unison(type_of(category, wave).unwrap());
                s.stage_unison = flag;
                s.unison = unison;
                s.note_on(60, 100);
                (0..24_000).map(|_| s.render_frame()).collect::<Vec<_>>()
            };
            let mono = |x: &[[f32; 2]]| x.iter().all(|f| f[0] == f[1]);
            let width = |x: &[[f32; 2]]| {
                let side: f32 = x.iter().map(|f| (f[0] - f[1]).powi(2)).sum();
                let mid: f32 = x.iter().map(|f| (f[0] + f[1]).powi(2)).sum();
                side / mid
            };
            // without the flag the knob and lane y are not heard; at Unison 0 the lanes agree
            assert_eq!(render(false, 3), render(false, 0), "{stage:?}");
            assert_eq!(render(true, 0), render(false, 0), "{stage:?}");
            assert!(mono(&render(false, 3)), "{stage:?}");
            let wide = width(&render(true, 3));
            assert!(wide > 0.01, "{stage:?} width {wide}");
        }
    }

    #[test]
    fn multi_and_super_without_p_words_ignore_the_unison_knob() {
        use crate::synth::{FwStage, SynthChain, SynthLayer, SynthOscMode};
        for (category, wave, stage) in [(5, 0, FwStage::Multi), (6, 2, FwStage::Super24(2))] {
            let render = |unison| {
                let mut s = SynthLayer::new(48_000.0);
                s.chain = SynthChain::FirmwareStrip;
                s.osc_mode = SynthOscMode::Analog;
                s.strip_stage = Some(stage);
                s.p_table = None;
                s.stage_unison_words = stage_unison(type_of(category, wave).unwrap());
                s.stage_unison = true;
                s.unison = unison;
                s.note_on(60, 100);
                (0..4_000).map(|_| s.render_frame()).collect::<Vec<_>>()
            };
            assert_eq!(render(0), render(3), "{stage:?}");
        }
    }

    #[test]
    fn the_noise_lane_seeds_are_the_image_words() {
        use crate::dsp_image::{self, ldr, tests::code_v166};
        use crate::synth::{fw_stages::NOISE_SEED, SynthLayer};
        let mut s = SynthLayer::new(48_000.0);
        s.stage_unison = true;
        s.note_on(60, 100);
        let lanes = [s.voices[0].stage.noise, s.uni_stages[0][0].noise];
        assert_eq!(lanes, [3, 4]);
        assert_eq!(lanes[0], NOISE_SEED);
        let Some(code) = code_v166() else { return };
        // ORG, core 2: `DM(0xB2EF9 / 0xB2EFA)`
        let org = dsp_image::image_of(&code, 2).unwrap();
        let sram = ldr::core_sram(org, 1).unwrap();
        assert_eq!([0xB2EF9, 0xB2EFA].map(|a| ldr::dm_word(&sram, a)), lanes);
    }
}
