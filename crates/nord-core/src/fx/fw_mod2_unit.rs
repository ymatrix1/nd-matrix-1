//! The synth unit's own Mod 2 words (`FirmwareFx::mod2_unit_words`, on since D1467) and the rate
//! conversion they need. `docs/research/fx-mod2-unit-port.md`.
//!
//! The Mod 2 ports hold the words of the organ and piano units, whose DSP unit processes 2 frames
//! of `FIRMWARE_FRAME_RATE_HZ` per call. The synth unit runs the same routines on 4 frames of
//! twice that rate, with its own words. A synth stage is the port built at `F` (no rate scaling),
//! patched with the words below, run at [`UNIT_RATE_HZ`].
//!
//! Provenance: VERIFIED, the synth unit's context (instance row, boot log, ARM messages of OS
//! v1.66) against the port's words: `python tools/fx_mod2_unit_port.py words`. Words that are not
//! listed here are the same on the synth and piano units and keep their value. The `VIBE` tap is a
//! time in frames, so it lasts half as long on the synth unit; the `ENS` centre words are factors
//! of the doubled depth (`c[6] depth - 2`), so their delay keeps its duration.
//!
//! The organ unit is not switched: the words its routines read are the piano unit's, except the
//! second channel output gain of `SPIN` (open, see the research note).

use super::canon_rate::CanonRate;

/// Frame rate of the synth unit, `2 x FIRMWARE_FRAME_RATE_HZ`. VERIFIED: 4 frames per call at the
/// call rate of the 2 frame units (`docs/research/fx-mod-call-rate.md`).
///
/// Check: `the_synth_unit_rate_is_its_block_count_times_the_frame_rate`.
pub(super) const UNIT_RATE_HZ: f32 = 86_804.69;

/// Delay and swing words of the synth unit over those of the piano unit, where they differ.
/// VERIFIED: ratio 2.0 at every captured value of `kFx2Amt` and `kFx2Rate`
/// (`python tools/fx_mod2_unit_port.py laws`).
pub(super) const DELAY_FACTOR: f32 = 2.0;

/// The law written delay words of `kFx2Type` `ty` that the synth unit doubles. `CHOR` (4, 5) is
/// not listed: its stage scales all six delay words. VERIFIED: as [`DELAY_FACTOR`].
///
/// Check: `tools/fx_mod2_unit_port.py words` (needs the ARM and SHARC images).
pub(super) const fn doubled_laws(ty: u8) -> &'static [i32] {
    match ty {
        2 | 3 => &[-16, -15],
        8 | 9 => &[2, 3, 4],
        _ => &[],
    }
}

/// Where the synth unit's `PHAS` table starts inside the port's table: it follows the 129 words
/// of the piano unit's. VERIFIED: the two pointers `c[0x1A]` and the DM words
/// (`python tools/fx_mod2_unit_port.py words`).
pub(super) const PHAS_TABLE_START: u32 = 129;

/// `PHAS` variation (`kFx2Type` 1). VERIFIED: image row and boot log.
///
/// Check: `tools/fx_mod2_unit_port.py words` (needs the ARM and SHARC images).
const PHAS1: &[(i32, u32)] = &[
    (-26, 0x3E20_0000),
    (-25, 0x3E80_0000),
    (12, 0x3E20_0000),
    (13, 0x3E80_0000),
];

/// The two biquads of the `CHOR` variation (`kFx2Type` 5), redesigned for twice the frame rate.
/// VERIFIED: ARM words.
///
/// Check: `tools/fx_mod2_unit_port.py words` (needs the ARM and SHARC images).
pub(super) const CHOR5_FILTERS: [(i32, u32); 8] = [
    (7, 0x3F7D_4010),
    (8, 0x3D38_2ED0),
    (9, 0x3F7A_801F),
    (10, 0xBF68_FA26),
    (15, 0x3F74_7D13),
    (16, 0x3F68_FA26),
    (19, 0x3C2F_FC00),
    (20, 0xBF7A_801F),
];

/// The same two biquads at the offsets of `VIBE` (`kFx2Type` 6). VERIFIED: ARM words.
///
/// Check: `tools/fx_mod2_unit_port.py words` (needs the ARM and SHARC images).
pub(super) const VIBE_FILTERS: [(i32, u32); 8] = [
    (-21, 0x3F7D_4010),
    (-20, 0x3D38_2ED0),
    (-19, 0x3F7A_801F),
    (-18, 0xBF68_FA26),
    (-13, 0x3F74_7D13),
    (-12, 0x3F68_FA26),
    (-9, 0x3C2F_FC00),
    (-8, 0xBF7A_801F),
];

/// `VIBE` words of the synth unit for both types. VERIFIED: boot log.
///
/// Check: `tools/fx_mod2_unit_port.py words` (needs the ARM and SHARC images).
pub(super) const VIBE_BOOT: [(i32, u32); 3] =
    [(-1, 0x3D03_E426), (0, 0x3D24_3FE6), (2, 0x3FC0_EF35)];

/// `SPIN` (`kFx2Type` 10): tap offsets, crossover and tap word. VERIFIED: image row and boot log.
///
/// Check: `tools/fx_mod2_unit_port.py words` (needs the ARM and SHARC images).
const SPIN: &[(i32, u32)] = &[
    (-5, 0xC248_0000),
    (-4, 0xC2B4_0000),
    (-3, 0xC210_0000),
    (-2, 0xC2D0_0000),
    (15, 0x3F7A_8EED),
    (16, 0x3CAE_2260),
    (17, 0x3F75_1DDA),
    (18, 0x3F75_1DDA),
    (30, 0xFFFF_FDA8),
];

/// `SPIN` variation (11). VERIFIED: ARM words.
///
/// Check: `tools/fx_mod2_unit_port.py words` (needs the ARM and SHARC images).
const SPIN_VARIATION: &[(i32, u32)] = &[
    (-5, 0xC248_0000),
    (-4, 0xC2B4_0000),
    (-3, 0xC210_0000),
    (-2, 0xC2D0_0000),
    (15, 0x3D2A_9660),
    (16, 0x3F75_569A),
    (17, 0x3F6A_AD35),
    (18, 0x3F6A_AD35),
    (30, 0xFFFF_FDA8),
];

/// The static words of the law table types (`PHAS`, `FLANG`, `ENS`, `SPIN`) that the synth unit
/// has of its own.
pub(super) const fn law_words(ty: u8) -> &'static [(i32, u32)] {
    match ty {
        1 => PHAS1,
        10 => SPIN,
        11 => SPIN_VARIATION,
        _ => &[],
    }
}

/// Runs `stage` once per frame of the chain, or, for a synth stage, at [`UNIT_RATE_HZ`] through a
/// converter of the chain rate `fs` (built on first use; `reserve_firmware_stages` preallocates).
/// A chain that already runs at [`UNIT_RATE_HZ`] needs none.
#[inline]
pub(super) fn through(
    conv: &mut Option<Box<CanonRate>>,
    synth: bool,
    fs: f32,
    frame: [f32; 2],
    mut stage: impl FnMut([f32; 2]) -> [f32; 2],
) -> [f32; 2] {
    if !synth || fs == UNIT_RATE_HZ {
        return stage(frame);
    }
    conv.get_or_insert_with(|| Box::new(converter(fs)))
        .process_frame(frame, stage)
}

/// Whether a chain at `fs` can run a synth stage. A chain at a host rate outside the D329
/// converter's range can be too far from [`UNIT_RATE_HZ`] for the ring; it keeps the piano words.
pub(super) fn supports(fs: f32) -> bool {
    fs == UNIT_RATE_HZ || CanonRate::fits(fs, UNIT_RATE_HZ)
}

/// The converter between the chain rate `fs` and the synth unit's rate, if [`supports`].
pub(super) fn converter(fs: f32) -> CanonRate {
    CanonRate::between(fs, UNIT_RATE_HZ)
}

#[cfg(test)]
mod tests {
    use super::super::fw_mod2::FwMod2Stage;
    use super::super::fw_mod2_law_stage::FwLawStage;
    use super::super::fw_vibe_stage::FwVibeStage;
    use super::super::{LayerFxChain, Mod2Type};
    use super::*;
    use crate::organ::FIRMWARE_FRAME_RATE_HZ;

    const F: f32 = FIRMWARE_FRAME_RATE_HZ as f32;

    fn at(ctx: &[u32], offset: i32) -> u32 {
        ctx[(offset + 0x20) as usize]
    }

    fn float(ctx: &[u32], offset: i32) -> f32 {
        f32::from_bits(at(ctx, offset))
    }

    #[test]
    fn a_synth_law_stage_doubles_the_delay_laws_and_takes_its_own_static_words() {
        for ty in [0u8, 1, 2, 3, 8, 9, 10, 11] {
            let piano = FwLawStage::new(ty, 90, 100, F).unwrap();
            let synth = FwLawStage::new_synth(ty, 90, 100, false).unwrap();
            assert!(synth.synth() && !piano.synth());
            let (p, s) = (&piano.state().1.ctx, &synth.state().1.ctx);
            for &o in doubled_laws(ty) {
                assert_eq!(float(s, o), DELAY_FACTOR * float(p, o), "{ty} c[{o}]");
            }
            for &(o, w) in law_words(ty) {
                assert_eq!(at(s, o), w, "{ty} c[{o}]");
            }
            // every word without a synth value of its own is the piano unit's
            for o in -0x20..0x26 {
                let own = doubled_laws(ty).contains(&o)
                    || law_words(ty).iter().any(|w| w.0 == o)
                    || (ty == 0 && o == 0x1A);
                assert!(own || at(s, o) == at(p, o), "{ty} c[{o}]");
            }
        }
        // the doubling does not accumulate over parameter writes
        let mut st = FwLawStage::new_synth(2, 90, 100, false).unwrap();
        let once = st.state().1.ctx;
        st.set_params(90, 100);
        st.set_params(90, 100);
        assert_eq!(st.state().1.ctx, once);
    }

    #[test]
    fn the_synth_phaser_reads_the_second_table() {
        let piano = FwLawStage::new(0, 64, 64, F).unwrap();
        let synth = FwLawStage::new_synth(0, 64, 64, false).unwrap();
        assert_eq!(
            at(&synth.state().1.ctx, 0x1A),
            at(&piano.state().1.ctx, 0x1A) + PHAS_TABLE_START
        );
    }

    #[test]
    fn a_synth_chorus_doubles_every_delay_past_the_piano_ring_limit() {
        for variation in [false, true] {
            let offs: &[i32] = if variation {
                &[-0x1C, -0x1B]
            } else {
                &[-0x1F, -0x19, -0x1E, -0x1D]
            };
            for (rate, amount) in [(0, 0), (64, 64), (0, 127), (127, 127)] {
                let piano = FwMod2Stage::new(variation, rate, amount, F);
                let synth = FwMod2Stage::new_synth(variation, rate, amount);
                assert!(synth.synth() && synth.variation() == variation);
                let (p, s) = (piano.core().words(), synth.core().words());
                for &o in offs {
                    assert_eq!(float(s, o), 2.0 * float(p, o), "{variation} c[{o}]");
                }
                // the LFO words are per call, and the calls a second are the same
                assert_eq!(at(s, -0x20), at(p, -0x20));
                assert_eq!(at(s, -0x1D) == at(p, -0x1D), variation);
                for &(o, w) in &CHOR5_FILTERS {
                    assert!(!variation || at(s, o) == w);
                }
            }
        }
        // 2 x (24 + 216) frames, far past the piano limit of 250
        let long = FwMod2Stage::new_synth(true, 0, 127);
        assert!((float(long.core().words(), -0x1B) - 480.0).abs() < 1.0);
    }

    #[test]
    fn a_synth_vibe_keeps_its_own_filters_across_the_variation_switch() {
        let mut st = FwVibeStage::new_synth(64, 64);
        let piano = FwVibeStage::new(64, 64, F);
        assert!(st.synth() && !piano.synth());
        let own = |st: &FwVibeStage| {
            VIBE_FILTERS
                .iter()
                .chain(&VIBE_BOOT)
                .all(|&(o, w)| at(&st.state().ctx, o) == w)
        };
        assert!(own(&st));
        st.set_variation(true);
        assert!(!own(&st));
        assert_eq!(float(&st.state().ctx, -8), 1.0);
        st.set_variation(false);
        assert!(own(&st));
        // the tap word is the piano unit's, so half as long in seconds
        assert_eq!(at(&st.state().ctx, -0x20), at(&piano.state().ctx, -0x20));
    }

    /// The Mod 2 output of one chain over a two tone signal.
    fn chain_out(ty: u8, frames: usize, on: bool, reserve: bool) -> Vec<[f32; 2]> {
        let mut c = LayerFxChain::new(48_000.0);
        c.mod1_unit_frames = frames;
        c.firmware_fx.mod2_unit_words = on;
        c.firmware_fx.mod_call_rate = false;
        c.mod2_type = Mod2Type::Chorus;
        c.mod2_type_raw = Some(ty);
        c.mod2_rate_raw = Some(80);
        c.mod2_amount = 0.8;
        if reserve {
            c.reserve_firmware_stages();
        }
        (0..6_000)
            .map(|i| {
                let x = [(i as f32 * 0.05).sin(), (i as f32 * 0.031).cos()];
                c.process_mod2(x[0], x[1], 1.0 / 48_000.0)
            })
            .collect()
    }

    #[test]
    fn the_switch_changes_synth_chains_only_and_reserved_chains_render_the_same() {
        for ty in 0..12 {
            let off = chain_out(ty, 4, false, false);
            let on = chain_out(ty, 4, true, false);
            assert_ne!(on, off, "synth type {ty}");
            assert!(on.iter().flatten().all(|x| x.is_finite() && x.abs() < 8.0));
            assert_eq!(on, chain_out(ty, 4, true, true), "reserved type {ty}");
            assert_eq!(
                chain_out(ty, 2, true, false),
                chain_out(ty, 2, false, false)
            );
        }
    }

    #[test]
    fn the_unit_rate_is_twice_the_frame_rate() {
        assert!((f64::from(UNIT_RATE_HZ) - 2.0 * FIRMWARE_FRAME_RATE_HZ).abs() < 0.01);
    }

    /// The pole words of both unit sets describe the same frequencies in hertz at their own rates.
    #[test]
    fn the_filter_poles_keep_their_frequencies_at_the_double_rate() {
        let hz = |word: u32, rate: f64| {
            -f64::from(f32::from_bits(word)).ln() * rate / std::f64::consts::TAU
        };
        for (offset, piano) in [(9, 0x3F75_1DD9_u32), (15, 0x3F69_EC52)] {
            let synth = CHOR5_FILTERS.iter().find(|w| w.0 == offset).unwrap().1;
            let (p, s) = (
                hz(piano, FIRMWARE_FRAME_RATE_HZ),
                hz(synth, f64::from(UNIT_RATE_HZ)),
            );
            assert!((s / p - 1.0).abs() < 0.03, "c[{offset}]: {p} Hz vs {s} Hz");
        }
    }

    #[test]
    fn the_two_filter_tables_are_one_set_at_two_offsets() {
        for (a, b) in CHOR5_FILTERS.iter().zip(VIBE_FILTERS) {
            assert_eq!(a.1, b.1);
        }
    }

    #[test]
    fn only_the_law_types_with_own_words_list_them() {
        for ty in 0..12u8 {
            assert_eq!(law_words(ty).is_empty(), ![1, 10, 11].contains(&ty), "{ty}");
            assert_eq!(
                doubled_laws(ty).is_empty(),
                ![2, 3, 8, 9].contains(&ty),
                "{ty}"
            );
        }
    }

    #[test]
    fn a_piano_stage_runs_on_the_chain_frames_and_a_synth_stage_on_twice_as_many() {
        let calls = |synth: bool| {
            let (mut conv, mut n) = (None, 0usize);
            for _ in 0..48_000 {
                through(&mut conv, synth, 48_000.0, [0.0; 2], |f| {
                    n += 1;
                    f
                });
            }
            (n, conv.is_some())
        };
        assert_eq!(calls(false), (48_000, false));
        let mut none = None;
        let y = through(&mut none, true, UNIT_RATE_HZ, [0.5; 2], |f| f);
        assert!(
            y == [0.5; 2] && none.is_none(),
            "no converter at the unit rate"
        );
        let (n, built) = calls(true);
        assert!(built && n.abs_diff(86_805) < 64, "{n}");
    }

    #[test]
    fn the_converter_passes_a_sine_without_gaps() {
        let mut conv = None;
        let (mut y1, mut y2, mut peak) = (0.0f32, 0.0f32, 0.0f32);
        for i in 0..96_000 {
            let ph = std::f64::consts::TAU * 1_000.0 * i as f64 / 48_000.0;
            let y = through(&mut conv, true, 48_000.0, [ph.sin() as f32; 2], |f| f)[0];
            if i > 1_000 {
                // 1 kHz at 48 kHz: the second difference of a unit sine stays below 0.018; a
                // dropped or zero filled frame is far above it.
                assert!((y - 2.0 * y1 + y2).abs() < 0.02, "gap at frame {i}");
                peak = peak.max(y.abs());
            }
            (y2, y1) = (y1, y);
        }
        assert!((peak - 1.0).abs() < 0.01, "{peak}");
    }

    #[test]
    fn a_chain_too_far_from_the_unit_rate_keeps_the_piano_words() {
        for fs in [44_100.0, 48_000.0, 96_000.0, 192_000.0, UNIT_RATE_HZ] {
            assert!(supports(fs), "{fs}");
        }
        assert!(!supports(8_000.0) && !supports(768_000.0));
        let out = |on: bool| -> Vec<[f32; 2]> {
            let mut c = LayerFxChain::new(768_000.0);
            c.mod1_unit_frames = 4;
            c.firmware_fx.mod2_unit_words = on;
            c.mod2_type = Mod2Type::Chorus;
            c.mod2_type_raw = Some(4);
            c.mod2_rate_raw = Some(80);
            c.mod2_amount = 0.8;
            c.reserve_firmware_stages();
            (0..4_000)
                .map(|i| {
                    let x = (i as f32 * 0.01).sin();
                    c.process_mod2(x, x, 1.0 / 768_000.0)
                })
                .collect()
        };
        assert_eq!(out(true), out(false));
    }

    /// Arrival times in ms of the delayed signal after an impulse, the dry frames left out.
    fn echoes_ms(ty: u8, synth: bool) -> (f32, f32) {
        let rate = if synth { UNIT_RATE_HZ } else { F };
        let mut c = LayerFxChain::new_native(rate);
        c.mod1_unit_frames = 4;
        c.firmware_fx.mod2_unit_words = synth;
        c.firmware_fx.mod_call_rate = false;
        c.mod2_type = Mod2Type::Chorus;
        c.mod2_type_raw = Some(ty);
        c.mod2_rate_raw = Some(0);
        c.mod2_amount = 1.0;
        let n = (0.05 * rate) as usize;
        // settle the parameter smoothers before the impulse
        let out: Vec<f32> = (0..3 * n)
            .map(|i| {
                let x = if i == 2 * n { 1.0 } else { 0.0 };
                c.process_mod2(x, x, 1.0 / rate)[0].abs()
            })
            .collect();
        let tail = &out[2 * n..];
        let ms = |i: usize| i as f32 * 1_000.0 / rate;
        let late = |i: &usize| ms(*i) > 0.5 && tail[*i] > 0.02;
        let first = (0..tail.len()).find(late).expect("a delayed copy");
        let last = (0..tail.len()).rev().find(late).expect("a delayed copy");
        (ms(first), ms(last))
    }

    #[test]
    fn ens_keeps_its_centre_delay_on_a_synth_layer() {
        // the routine multiplies its -167 centre by the depth, which the synth unit doubles
        let centre = |synth: bool| {
            let (first, last) = echoes_ms(8, synth);
            0.5 * (first + last)
        };
        let (p, s) = (centre(false), centre(true));
        assert!((s / p - 1.0).abs() < 0.1, "{p} ms piano, {s} ms synth");
    }

    #[test]
    fn the_vibe_tap_lasts_half_as_long_on_a_synth_layer() {
        // -600 words go straight to the address register, on both units
        let (p, s) = (echoes_ms(6, false), echoes_ms(6, true));
        assert!((s.0 / p.0 - 0.5).abs() < 0.1, "{p:?} {s:?}");
    }

    #[test]
    fn the_synth_unit_rate_is_its_block_count_times_the_frame_rate() {
        let blocks = super::super::fw_params::fx_verified_words::int("blocks_synth") as f64;
        let want = blocks * crate::organ::FIRMWARE_FRAME_RATE_HZ;
        assert!((f64::from(UNIT_RATE_HZ) - want).abs() < 0.01, "{want}");
    }
}
