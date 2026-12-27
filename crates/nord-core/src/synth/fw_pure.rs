//! Firmware ANALOG PURE sine, triangle and pulse stages, and the pulse words of the SYNC pulse
//! waves (`SynthLayer::fw_pure_waves`, on by default through `FirmwareOptions`, D1319).
//!
//! Spec: `docs/specs/synth-engine.md` section 4.3; evidence `docs/research/synth-pure-waves.md`;
//! bit-exact Python models `tools/synth_wave_model.py` (`stage_sine`, `stage_triangle`,
//! `stage_pulse`: 320 of 320 oracle words each), golden `tools/synth_stage_golden12.py` ->
//! `tests_fw_stage_golden12.rs`.
//!
//! One oscillator of one lane at weight 1 and gain 1; the level (`P[16]`) stays with the P table.
//! `t` is the phase in cycles and `i_sy` the increment in cycles per SY frame, so the fades and
//! band-limiting windows sit at the same Hz at any engine rate. The PURE stages do not read Osc Ctrl
//! (`docs/research/synth-osc-ctrl-fixed.md`); the SYNC stage does, as its spread word.

use super::hw_saw::{firmware_saw_core, firmware_saw_fade};
use super::{FwStage, SynthLayer, SynthOscMode};
use crate::phase_wrap::wrap_pos;

/// VERIFIED: pulse words `DM(0xC15AE)` the ARM writes per wave type (run of the strip apply
/// function `0xC01CE7D8`, `tools/synth_p_writer.py`, `docs/research/data/synth-p-words.csv`,
/// checked by `pulse_words_match_the_arm_capture`). Types 3, 4, 5 (PURE square, pulse 33, 10).
const PURE_PULSE_WORDS: [u32; 3] = [0x4000_0000, 0x2AAA_AAC0, 0x0CCC_CCD0];
/// VERIFIED: as [`PURE_PULSE_WORDS`], types 31 and 32 (SYNC pulse 33, 10).
/// Checked by `tests::pulse_words_match_the_arm_capture`.
const SYNC_PULSE_WORDS: [u32; 2] = [0x5555_5580, 0x7333_3300];

/// VERIFIED: polynomial of the sine helper `0x12522E` and fade constants of stage `0x120CD0`
/// (image words; `tools/synth_wave_oracle.py --stage 0x120CD0`, 320 of 320 words).
const SINE_C: [u32; 4] = [0x3FC9_0FAC, 0xBF25_591E, 0x3DA2_ACAA, 0xBB8D_EBE6];
const SINE_FADE_A: u32 = 0x3F30_F34B;
const SINE_FADE_B: u32 = 0x3E6B_EF0F;
const SINE_FADE_C: u32 = 0x400A_E2EB;
/// VERIFIED: `FOUR_THIRDS` of the parabola helper `0x1251D4` (image word; stage `0x121183`,
/// 320 of 320 words).
/// Checked by `shape_stage_constants_are_the_image_words` and
/// `tests::sine_and_triangle_match_the_stage_model_golden_grid`.
const FOUR_THIRDS: u32 = 0x3FAA_AA8F;

/// Firmware identity of a program's ANALOG wave where the stage or its pulse word is ported here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PureWave {
    /// PURE wave 0 (stage `0x120CD0`).
    Sine,
    /// PURE wave 1 (stage `0x121183`).
    Triangle,
    /// PURE waves 3..5 (stage `0x121B99`) with their pulse word.
    Pulse(u32),
    /// SYNC waves 4 and 5 (stage `0x122C5C`) with their pulse word.
    SyncPulse(u32),
}

impl PureWave {
    /// Identity of an ANALOG `(category, wave)` pair, `None` for every other wave.
    pub fn from_category_wave(category: u8, wave: u8) -> Option<Self> {
        match (category, wave) {
            (0, 0) => Some(Self::Sine),
            (0, 1) => Some(Self::Triangle),
            (0, 3..=5) => Some(Self::Pulse(PURE_PULSE_WORDS[usize::from(wave - 3)])),
            (2, 4..=5) => Some(Self::SyncPulse(SYNC_PULSE_WORDS[usize::from(wave - 4)])),
            _ => None,
        }
    }
}

impl SynthLayer {
    /// The wave the render plays with the firmware: needs the switch, the strip chain and the
    /// ANALOG mode. An explicit panel pulse width (`pure_pulse_width` cleared) wins over the
    /// firmware pulse.
    #[inline]
    pub(super) fn pure_render_wave(&self, strip: bool) -> Option<PureWave> {
        self.pure_wave.filter(|w| {
            strip
                && self.fw_pure_waves
                && self.osc_mode == SynthOscMode::Analog
                && (!matches!(w, PureWave::Pulse(_)) || self.pure_pulse_width.is_some())
        })
    }
}

/// The SYNC 3..5 stage with the pulse word of the wave; every other stage unchanged.
#[inline]
pub(super) fn sync_stage(stage: FwStage, pure: Option<PureWave>) -> FwStage {
    match (stage, pure) {
        (FwStage::Sync3, Some(PureWave::SyncPulse(word))) => FwStage::Sync3Pulse(word),
        _ => stage,
    }
}

/// Stage `0x120CD0`: a seventh order odd polynomial sine that fades out at high pitch.
#[inline]
pub(super) fn pure_sine(t: f32, i_sy: f32) -> f32 {
    let f = 2.0 * i_sy;
    let (a, b) = (f32::from_bits(SINE_FADE_A), f32::from_bits(SINE_FADE_B));
    let g = f32::from_bits(SINE_FADE_C) * (b + (a - f).clamp(-b, b));
    // `x = (phase - 0xC0000000) 2^-30`: four times the signed distance from 3/4 cycle
    let u = 4.0 * (wrap_pos(t + 0.75, 1.0) - 0.5).abs() - 1.0;
    let q = u * u;
    let [c12, c14, c16, c18] = SINE_C.map(f32::from_bits);
    g * u * (c12 + q * (c14 + q * (c16 + q * c18)))
}

/// `p` in `[0, 1)` for a phase shifted back by less than one cycle.
#[inline]
fn cycle(p: f32) -> f32 {
    if p >= 0.0 {
        return p;
    }
    // a tiny negative `p` rounds `p + 1` to 1.0, which is phase 0
    let q = p + 1.0;
    if q < 1.0 {
        q
    } else {
        0.0
    }
}

/// One sample of the parabola helper `0x1251D4` at phase `p` (cycles): `xo^2 - w^3 r6`.
#[inline]
fn parabola(p: f32, inv_a: f32, r6: f32) -> f32 {
    let p = cycle(p);
    let x = 2.0 * if p < 0.5 { p } else { p - 1.0 };
    let xo = 2.0 * p - 1.0;
    let w = 1.0 - (x * inv_a).abs().min(1.0);
    xo * xo - w * w * w * r6
}

/// Stage `0x121183`: the difference of two parabolas half a cycle apart. The corner window comes
/// from the pitch word; the second call scales the corner term by 4/3 once more than the first.
#[inline]
pub(super) fn pure_triangle(t: f32, i_sy: f32) -> f32 {
    let f = (2.0 * i_sy).max(1e-9);
    let third = f32::from_bits(FOUR_THIRDS);
    let inv_a = 0.5 / f;
    let r6 = f * third;
    let y = parabola(t, inv_a, r6) - parabola(t - 0.5, inv_a, r6 * third);
    firmware_saw_fade(i_sy) * y
}

/// Stage `0x121B99`: the firmware saw minus the same saw `2 word` cycles later, so the duty is
/// `2 word / 2^32` and the wave has no DC. `dt` is the render increment of the wrap step.
#[inline]
pub(super) fn pure_pulse(t: f32, dt: f32, i_sy: f32, word: u32) -> f32 {
    let duty = word.wrapping_mul(2) as f32 / 4_294_967_296.0;
    let step = dt.max(1e-9);
    let late = firmware_saw_core(cycle(t - duty), step);
    firmware_saw_fade(i_sy) * (firmware_saw_core(t, step) - late)
}

#[cfg(test)]
mod tests {
    use super::super::fw_sync3::sync3_pulse;
    use super::super::tests_fw_stage_golden12 as gold;
    use super::super::tests_fw_stage_golden12_pulse as pulses;
    use super::super::tests_fw_stage_golden12_sync as syncs;
    use super::*;

    fn worst(out: &[u32], mut got: impl FnMut(usize) -> f32) -> f32 {
        (0..out.len())
            .map(|i| (got(i) - f32::from_bits(out[i])).abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn sine_and_triangle_match_the_stage_model_golden_grid() {
        let v = |w: &[u32], i: usize| f32::from_bits(w[i]);
        let s = worst(&gold::SINE_OUT, |i| {
            pure_sine(v(&gold::SINE_PHASE, i), v(&gold::SINE_DT, i))
        });
        assert!(s < 2e-6, "sine {s}");
        let t = worst(&gold::TRI_OUT, |i| {
            pure_triangle(v(&gold::TRI_PHASE, i), v(&gold::TRI_DT, i))
        });
        assert!(t < 2e-5, "triangle {t}");
    }

    #[test]
    fn pulse_matches_the_stage_model_golden_grid() {
        let v = |w: &[u32], i: usize| f32::from_bits(w[i]);
        let e = worst(&pulses::PULSE_OUT, |i| {
            let dt = v(&pulses::PULSE_DT, i);
            // equal blocks of rows, one per pulse word
            let block = pulses::PULSE_OUT.len() / pulses::PULSE_WORDS.len();
            let word = pulses::PULSE_WORDS[i / block];
            pure_pulse(v(&pulses::PULSE_PHASE, i), dt, dt, word)
        });
        assert!(e < 2e-5, "pulse {e}");
    }

    #[test]
    fn sync_pulses_match_the_stage_model_golden_grid() {
        let v = |w: &[u32], i: usize| f32::from_bits(w[i]);
        let i_sy = f32::from_bits(syncs::SYNC_DT);
        let e = worst(&syncs::SYNC_OUT, |i| {
            let (t, s) = (v(&syncs::SYNC_PHASE, i), v(&syncs::SYNC_SHAPE, i));
            sync3_pulse(t, i_sy, s, syncs::SYNC_WORD[i])
        });
        assert!(e < 2e-5, "sync {e}");
    }

    #[test]
    fn pulse_words_match_the_arm_capture() {
        let csv = include_str!("../../../../docs/research/data/synth-p-words.csv");
        for (ty, category, wave) in [(3, 0, 3), (4, 0, 4), (5, 0, 5), (31, 2, 4), (32, 2, 5)] {
            let word = match PureWave::from_category_wave(category, wave) {
                Some(PureWave::Pulse(w) | PureWave::SyncPulse(w)) => w,
                other => panic!("{other:?}"),
            };
            let prefix = format!("{ty},0,0,0xc15ae,");
            let row = csv.lines().find(|l| l.starts_with(&prefix)).expect("row");
            assert!(row.contains(&format!("{word:#010x}")), "type {ty}: {row}");
        }
    }

    #[test]
    fn pulse_widths_are_a_half_a_third_and_a_tenth() {
        let duty = |w: u32| f64::from(w.wrapping_mul(2)) / 4_294_967_296.0;
        let want = [0.5, 1.0 / 3.0, 0.1];
        for (w, d) in PURE_PULSE_WORDS.into_iter().zip(want) {
            assert!((duty(w) - d).abs() < 1e-7, "{w:#x}");
        }
    }

    #[test]
    fn the_switch_the_chain_and_a_panel_width_gate_the_firmware_wave() {
        assert!(!SynthLayer::legacy(48_000.0).fw_pure_waves);
        let mut l = SynthLayer::new(48_000.0);
        assert!(
            l.fw_pure_waves,
            "a bare layer plays the firmware waves (D1319)"
        );
        l.pure_wave = Some(PureWave::Pulse(PURE_PULSE_WORDS[1]));
        l.pure_pulse_width = Some(0.33);
        l.fw_pure_waves = false;
        assert_eq!(l.pure_render_wave(true), None, "switch off");
        l.fw_pure_waves = true;
        assert_eq!(l.pure_render_wave(true), l.pure_wave);
        assert_eq!(l.pure_render_wave(false), None, "no strip chain");
        l.pure_pulse_width = None;
        assert_eq!(l.pure_render_wave(true), None, "panel width wins");
        let sync = PureWave::from_category_wave(2, 4);
        assert_eq!(
            sync_stage(FwStage::Sync3, sync),
            FwStage::Sync3Pulse(SYNC_PULSE_WORDS[0])
        );
        assert_eq!(sync_stage(FwStage::Sync3, None), FwStage::Sync3);
        assert_eq!(sync_stage(FwStage::Sync6, sync), FwStage::Sync6);
    }

    #[test]
    fn a_phase_a_hair_below_zero_wraps_to_zero_not_one() {
        assert_eq!(cycle(-1e-9), 0.0);
        assert_eq!(cycle(-0.25), 0.75);
        assert_eq!(cycle(0.5), 0.5);
    }

    #[test]
    fn only_the_ported_waves_have_an_identity() {
        assert_eq!(PureWave::from_category_wave(0, 2), None, "PURE saw");
        assert_eq!(PureWave::from_category_wave(0, 6), None, "noise");
        assert_eq!(PureWave::from_category_wave(2, 3), None, "SYNC square");
        assert_eq!(PureWave::from_category_wave(3, 0), None, "SHAPE");
    }
}
