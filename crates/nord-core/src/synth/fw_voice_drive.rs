//! The per-voice Filter Drive stage after the filter (opt-in `--synth-filter-drive`,
//! `docs/research/synth-filter-drive.md`).
//!
//! The ARM writes a gain and an output level per Drive setting to words `0x2A..0x2D` of the voice
//! strip (and a table flag to `0x2E`); PNO core 2 (pc `0x127CEE..`) multiplies the filtered sample
//! by the gain, looks it up in a table and scales the result. The words and the table depend on the
//! filter type: the Ladder24 stage (`0x12549D`) has its own, every other type shares the second set
//! (pc `0x120C20..0x120C67`). The chip oversamples around the table; this port applies the curve
//! once per sample.
//!
//! EMPIRICAL (LLE audio, `docs/research/synth-filter-drive.md`, Ladder24, re-run 2026-12-26; no
//! test repeats it):
//! the amp envelope and the key velocity act on the signal before the stage and the layer level
//! after it. `Scream Lead AT`, effects off: Drive 3 over Drive 0 is +2.9 dB held and +3.8 dB once
//! the note has decayed (the small signal ratio `4.0 * 0.16 / (0.9 * 0.46)` with the second word as
//! the output scale), a softer note moves it to +3.8 dB, layer level 25 leaves it at +2.9 dB.

use super::p_words::GAIN_PER_P16;
use crate::synth_types::FilterModel;

/// Chip units per native unit at the stage input, for an oscillator row of gain `row_gain` whose
/// wave the firmware plays at `lle_level` (`p_lle::lle_level`, ANALOG only). `fw_stage` says the
/// FM or WAVE firmware stage plays, whose output already holds its `P[16]`.
///
/// The chip feeds the stage `P[16]` times the oscillator; the native voice feeds it `row_gain`
/// times `0.25` (`VOICE_OSC_SCALE`), and `lle_level` is `GAIN_PER_P16 * P[16]`.
///
/// EMPIRICAL (one LLE probe run, `docs/research/synth-pluck-drive-units.md`; no test repeats it,
/// `a_native_square_reaches_the_stage_at_the_chip_level` checks the arithmetic only): for the pure
/// square the chip
/// buffer in front of the stage `DM(0xC1F89)` holds `+-0.175 = P[16]` with the filter open and the
/// native voice `+-0.070`, a ratio of 2.5. EMPIRICAL for the FM and WAVE stages: the Drive steps of
/// one FM and one WAVE program match the LLE within 0.4 dB in level and 2nd harmonic and, at
/// Drive 1 to 3, within 0.6 dB in the 3rd (`tools/synth_drive_units.py`,
/// `docs/research/synth-pluck-drive-units.md` s7; CSV bounds checked by
/// `tools/verify_synth_filter_drive.py`). Anything else (samples, placeholders) has no measured level and keeps the
/// native sample as it is (ASSUMED).
pub(super) fn chip_units(lle_level: Option<f32>, row_gain: f32, fw_stage: bool) -> f32 {
    let saw_anchor = 1.0 / (GAIN_PER_P16 * 0.25);
    match lle_level {
        Some(l) if row_gain > 0.0 => saw_anchor * l / row_gain,
        _ if fw_stage => saw_anchor,
        _ => 1.0,
    }
}

/// [`fw_voice_drive`] on a native sample: into chip units, through the stage and back, so the
/// small signal level is that of the words and only the curve depends on `units`.
pub(super) fn fw_voice_drive_at(x: f32, filter_drive: f32, model: FilterModel, units: f32) -> f32 {
    fw_voice_drive(x * units, filter_drive, model) / units
}

/// VERIFIED: `(gain, level)` for Drive `0..=3` on Ladder24, the f32 words `DM(0xE002A)` and
/// `DM(0xE002C)` in the ARM's messages of a full-machine run, one program with only the two Drive
/// bits changed (`docs/research/synth-filter-drive.md`), exact. The same pairs are the ARM table
/// at `0xC02F72C4` (OS v1.66, 12-byte records), checked by
/// `the_words_equal_the_arm_table_of_the_image`.
const LADDER_WORDS: [(f32, f32); 4] = [(0.9, 0.46), (1.5, 0.28), (2.5, 0.2), (4.0, 0.16)];

/// VERIFIED: the same words for LP12, LP24, HighPass and BandPass, Drive `1..=3` (the same run with
/// the filter type changed; ARM table at `0xC02F72A0`,
/// `the_words_equal_the_arm_table_of_the_image`). Drive `0` is `(0.5, 2.0)` with the flag word `0`,
/// which makes the DSP
/// read the three-word table `-1, 0, 1` at `DM(0xC08E0)`: an exact bypass.
const WORDS: [(f32, f32); 3] = [(0.85, 1.0), (1.8, 0.6), (3.0, 0.4)];

/// The coefficients `[a, b1, .., b5]` of `a tanh(b1 u + b2 u^2 + .. + b5 u^5)`, positive and
/// negative input.
type Curve = [[f32; 6]; 2];

/// VERIFIED: a least squares fit of the Ladder24 table at `DM(0xC06DF)` of PNO core 2, 512 words per
/// unit each side (the table is firmware data and is not copied); within 0.0026 of full scale on all
/// 1025 words, `the_fitted_curves_stay_close_to_every_word_of_the_image_tables`.
const LADDER_CURVE: Curve = [
    [0.94429, 2.88665, -0.03979, 4.49264, 0.0, 0.0],
    [0.99794, 2.74623, -0.05261, 4.48248, 0.0, 0.0],
];

/// VERIFIED: a least squares fit of the table of the other filter types at `DM(0xB02E8)` of PNO
/// core 2 (not copied), slope at zero held at the table's 1.568; within 0.0054 of full scale on all
/// 1025 words, `the_fitted_curves_stay_close_to_every_word_of_the_image_tables`. The table is
/// strongly asymmetric: the positive side stops near 0.31, the negative side reaches -1. That
/// asymmetry is where the even harmonics of a driven voice come from.
const CURVE: Curve = [
    [
        0.313924, 4.994834, -5.551756, 41.54077, -129.33288, 111.39897,
    ],
    [1.002201, 1.564557, 1.608732, -4.428236, 8.404112, -4.351677],
];

/// A table's curve for an input in `-1..=1` (clamped).
fn saturate(curve: &Curve, x: f32) -> f32 {
    let u = x.abs().min(1.0);
    let [a, b1, b2, b3, b4, b5] = curve[usize::from(x < 0.0)];
    (a * (u * (b1 + u * (b2 + u * (b3 + u * (b4 + u * b5))))).tanh()).copysign(x)
}

/// The Drive stage for one sample `x` (chip units: the filter output times envelope and velocity)
/// at the layer's `filter_drive` (`0..=1`, four panel settings) and filter type.
pub fn fw_voice_drive(x: f32, filter_drive: f32, model: FilterModel) -> f32 {
    let step = crate::exact_round::round(filter_drive.clamp(0.0, 1.0) * 3.0) as usize;
    let (curve, (gain, level)) = match (model, step) {
        (FilterModel::Ladder24, _) => (&LADDER_CURVE, LADDER_WORDS[step]),
        (_, 0) => return x,
        _ => (&CURVE, WORDS[step - 1]),
    };
    level * saturate(curve, gain * x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_sampled_table_points() {
        for (x, want) in [(0.25, 0.620_769), (0.5, 0.910_439), (1.0, 0.945_113)] {
            assert!((saturate(&LADDER_CURVE, x) - want).abs() < 0.0025, "{x}");
        }
        for (x, want) in [(-0.25, -0.635_285), (-0.5, -0.956_74), (-1.0, -0.998_524)] {
            assert!((saturate(&LADDER_CURVE, x) - want).abs() < 0.0025, "{x}");
        }
        assert_eq!(saturate(&LADDER_CURVE, 0.0), 0.0);
        assert_eq!(saturate(&LADDER_CURVE, 9.0), saturate(&LADDER_CURVE, 1.0));
    }

    #[test]
    fn matches_the_other_types_table_points() {
        for (x, want) in [
            (0.125, 0.166_303),
            (0.25, 0.258_203),
            (0.5, 0.292_716),
            (1.0, 0.312_501),
            (-0.125, -0.211_035),
            (-0.25, -0.424_255),
            (-0.5, -0.771_038),
            (-1.0, -1.0),
        ] {
            assert!((saturate(&CURVE, x) - want).abs() < 0.0053, "{x}");
        }
        assert!((saturate(&CURVE, 1e-4) / 1e-4 - 1.568).abs() < 0.01);
    }

    #[test]
    fn every_other_type_takes_its_own_words_at_drive_one_to_three() {
        let types = [
            FilterModel::Lp12,
            FilterModel::Lp24,
            FilterModel::HighPass,
            FilterModel::BandPass,
        ];
        for model in types {
            for (drive, gain, level) in [(1.0, 0.85, 1.0), (2.0, 1.8, 0.6), (3.0, 3.0, 0.4)] {
                for x in [-0.4, 0.05, 0.3] {
                    let want = level * saturate(&CURVE, gain * x);
                    let got = fw_voice_drive(x, drive / 3.0, model);
                    // not `==`: a release build may fold `tanh` here and differ by 1 ulp
                    let tol = 2.0 * f32::EPSILON * want.abs();
                    assert!((got - want).abs() <= tol, "{model:?}: {got} vs {want}");
                }
            }
        }
    }

    #[test]
    fn a_rendered_layer_takes_the_stage_of_its_filter_type() {
        use crate::synth::{SynthChain, SynthLayer};
        // Drive 0 is a bypass outside the ladder, so the switch leaves such a layer as it was.
        let gap = |model| {
            let render = |on: bool| {
                let mut s = SynthLayer::new(48_000.0);
                s.chain = SynthChain::FirmwareStrip;
                s.filter_model = model;
                s.filter_drive = 0.0;
                s.fw_filter_drive = on;
                // the switch moves the oscillator constant before the filter; hold that equal
                s.fw_osc_pre_filter = true;
                s.note_on(48, 127);
                (0..4_800).map(|_| s.render_frame()[0]).collect::<Vec<_>>()
            };
            let (off, on) = (render(false), render(true));
            let peak = off.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
            let diff = off
                .iter()
                .zip(&on)
                .fold(0.0_f32, |m, (a, b)| m.max((a - b).abs()));
            diff / peak
        };
        assert!(gap(FilterModel::Lp24) < 1e-3, "{}", gap(FilterModel::Lp24));
        assert!(
            gap(FilterModel::Ladder24) > 0.05,
            "{}",
            gap(FilterModel::Ladder24)
        );
    }

    #[test]
    fn only_the_other_types_bypass_drive_zero_and_bend_one_side() {
        assert_eq!(fw_voice_drive(0.3, 0.0, FilterModel::Lp24), 0.3);
        assert_ne!(fw_voice_drive(0.3, 0.0, FilterModel::Ladder24), 0.3);
        // DC of one period of a sine through Drive 1: the two sides differ far more outside the
        // ladder.
        let dc = |model| {
            (0..64)
                .map(|n| {
                    let x = 0.5 * (core::f32::consts::TAU * n as f32 / 64.0).sin();
                    fw_voice_drive(x, 1.0 / 3.0, model)
                })
                .sum::<f32>()
                / 64.0
        };
        assert!(dc(FilterModel::Lp24) < -0.04, "{}", dc(FilterModel::Lp24));
        assert!(dc(FilterModel::Ladder24).abs() < 0.01);
    }

    #[test]
    fn more_drive_compresses_a_loud_sample_and_lifts_a_quiet_one() {
        let quiet: Vec<f32> = [0.0, 0.34, 0.67, 1.0]
            .map(|d| fw_voice_drive(0.01, d, FilterModel::Ladder24))
            .to_vec();
        assert!(quiet.windows(2).all(|w| w[1] > w[0]), "{quiet:?}");
        let at = |x, d| fw_voice_drive(x, d, FilterModel::Ladder24);
        let ratio = |d| at(0.25, d) / at(0.025, d);
        assert!(ratio(1.0) < ratio(0.0) * 0.6);
    }

    #[test]
    fn envelope_and_velocity_act_before_the_stage() {
        use crate::synth::{SynthChain, SynthLayer};
        // Drive 3 over Drive 0, in dB, over `frames` of a held or released note.
        let step = |velocity: u8, released: bool| {
            let rms = |drive: f32| {
                let mut s = SynthLayer::new(48_000.0);
                s.chain = SynthChain::FirmwareStrip;
                s.filter_model = FilterModel::Ladder24;
                s.filter_drive = drive;
                s.fw_filter_drive = true;
                s.amp_velocity = 1.0;
                s.release_sec = 0.2;
                s.note_on(48, velocity);
                let mut frames: Vec<f32> = (0..9_600).map(|_| s.render_frame()[0]).collect();
                if released {
                    s.note_off(48);
                    frames = (0..19_200).map(|_| s.render_frame()[0]).collect();
                    frames.drain(..14_400);
                }
                (frames.iter().map(|v| v * v).sum::<f32>() / frames.len() as f32).sqrt()
            };
            20.0 * (rms(1.0) / rms(0.0)).log10()
        };
        // small signal: gain times level of the words, 1.75 / 1.13
        let linear = 20.0 * (4.0_f32 * 0.16 / (0.9 * 0.46)).log10();
        let loud = step(127, false);
        assert!(loud < linear - 1.0, "{loud}");
        assert!((step(1, false) - linear).abs() < 0.5, "{}", step(1, false));
        assert!(
            (step(127, true) - linear).abs() < 0.5,
            "{}",
            step(127, true)
        );
    }

    #[test]
    fn the_layer_drive_is_heard_only_with_the_switch() {
        use crate::synth::{SynthChain, SynthLayer};
        let render = |drive: f32, on: bool| {
            let mut s = SynthLayer::new(48_000.0);
            s.chain = SynthChain::FirmwareStrip;
            s.filter_drive = drive;
            s.fw_filter_drive = on;
            s.note_on(48, 100);
            (0..4_800).map(|_| s.render_frame()[0]).collect::<Vec<_>>()
        };
        assert_eq!(render(0.0, false), render(1.0, false));
        assert_ne!(render(0.0, true), render(1.0, true));
        assert!(render(1.0, true).iter().all(|v| v.is_finite()));
    }

    #[test]
    fn a_filter_off_layer_takes_the_stage_only_with_its_own_switch() {
        use crate::synth::{SynthChain, SynthLayer};
        let render = |stage: bool, filter_off: bool| {
            let mut s = SynthLayer::new(48_000.0);
            s.chain = SynthChain::FirmwareStrip;
            s.filter_on = false;
            s.filter_drive = 1.0;
            s.fw_filter_drive = stage;
            s.fw_drive_filter_off = filter_off;
            s.note_on(48, 100);
            (0..4_800).map(|_| s.render_frame()[0]).collect::<Vec<_>>()
        };
        assert_eq!(render(true, false), render(false, false));
        assert_ne!(render(true, true), render(true, false));
        assert!(!SynthLayer::new(48_000.0).fw_drive_filter_off);
    }

    #[test]
    fn a_native_square_reaches_the_stage_at_the_chip_level() {
        // pure square: chip 0.175 at the stage input, native `row gain * 0.25`
        for row_gain in [1.6 * 0.175, 0.27, 1.0] {
            let units = chip_units(Some(1.6 * 0.175), row_gain, false);
            assert!((row_gain * 0.25 * units - 0.175).abs() < 1e-6, "{row_gain}");
        }
        assert_eq!(chip_units(None, 3.8, true), 2.5);
        assert_eq!(chip_units(None, 1.0, false), 1.0);
        assert_eq!(chip_units(Some(0.28), 0.0, false), 1.0);
    }

    #[test]
    fn the_units_move_the_curve_and_not_the_small_signal_level() {
        for drive in [0.0, 1.0 / 3.0, 1.0] {
            for model in [FilterModel::Lp24, FilterModel::Ladder24] {
                let small = fw_voice_drive_at(1e-4, drive, model, 2.5);
                let plain = fw_voice_drive(1e-4, drive, model);
                assert!((small / plain - 1.0).abs() < 0.01, "{model:?} {drive}");
            }
        }
        // second harmonic of a small sine: proportional to the level the curve sees
        let h2 = |units: f32| {
            (0..64)
                .map(|n| {
                    let w = core::f32::consts::TAU * n as f32 / 64.0;
                    let y = fw_voice_drive_at(0.02 * w.sin(), 1.0 / 3.0, FilterModel::Lp24, units);
                    y * (2.0 * w).cos()
                })
                .sum::<f32>()
                .abs()
        };
        assert!(
            (h2(2.5) / h2(1.0) - 2.5).abs() < 0.3,
            "{}",
            h2(2.5) / h2(1.0)
        );
    }

    #[test]
    fn a_rendered_layer_drives_the_stage_in_chip_units() {
        use crate::synth::{SynthChain, SynthLayer};
        // The measured wave level reaches the render only through the drive stage here (the table
        // is not `lle`), so it must change a driven render and leave an undriven one alone.
        let render = |level: f32, on: bool| {
            let mut s = SynthLayer::new(48_000.0);
            s.chain = SynthChain::FirmwareStrip;
            s.filter_model = FilterModel::Lp24;
            s.filter_drive = 1.0 / 3.0;
            s.fw_filter_drive = on;
            s.lle_level = Some(level);
            s.note_on(48, 100);
            (0..4_800).map(|_| s.render_frame()[0]).collect::<Vec<_>>()
        };
        assert_eq!(render(0.28, false), render(1.6, false));
        assert_ne!(render(0.28, true), render(1.6, true));
    }

    #[test]
    fn drive_words_equal_the_arm_records() {
        let Some(arm) = crate::synth::tests_fw_image_words::arm_code() else {
            return;
        };
        // 12 byte records `(flag, gain, level)`: four of the other types, then four of Ladder24.
        let record = |k: usize| {
            let at = 0x2F_7290 + 12 * k;
            let word = |i: usize| u32::from_le_bytes(arm[at + 4 * i..][..4].try_into().unwrap());
            (word(0), (f32::from_bits(word(1)), f32::from_bits(word(2))))
        };
        assert_eq!(record(0), (0, (0.5, 2.0)), "Drive 0 is the flagless bypass");
        for (k, words) in WORDS.iter().enumerate() {
            assert_eq!(record(1 + k), (1, *words), "other types, Drive {}", k + 1);
        }
        for (k, words) in LADDER_WORDS.iter().enumerate() {
            assert_eq!(record(4 + k), (1, *words), "Ladder24, Drive {k}");
        }
    }

    #[test]
    fn saturated_drive_steps_are_the_level_word_ratios() {
        // The -4.3, -7.2, -9.2 dB of `docs/research/synth-filter-drive.md`.
        for (drive, db) in [(1, -4.3), (2, -7.2), (3, -9.2)] {
            let got = 20.0 * (LADDER_WORDS[drive].1 / LADDER_WORDS[0].1).log10();
            assert!((got - db).abs() < 0.05, "Drive {drive}: {got}");
        }
    }

    #[test]
    fn the_words_equal_the_arm_table_of_the_image() {
        // OS v1.66: records of `(gain, level, 1)` words; runs only with the update file.
        let Ok(path) = std::env::var("NS4_WAVE_TABLES") else {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        };
        let path = std::path::Path::new(&path);
        let (code, os) = crate::dsp_image::bank0_code_and_version(path).unwrap();
        if os != Some(166) {
            nord_testskip::skip("NS4_WAVE_TABLES does not name the v1.66 update file");
            return;
        }
        let pair = |addr: u32| {
            let at = (addr - 0xC000_0000) as usize;
            let word = |i: usize| f32::from_le_bytes(code[at + 4 * i..][..4].try_into().unwrap());
            (word(0), word(1))
        };
        for (k, want) in WORDS.iter().enumerate() {
            assert_eq!(pair(0xC02F_72A0 + 12 * k as u32), *want, "drive {}", k + 1);
        }
        for (k, want) in LADDER_WORDS.iter().enumerate() {
            assert_eq!(pair(0xC02F_72C4 + 12 * k as u32), *want, "ladder drive {k}");
        }
    }

    /// Both fitted curves against every word of their firmware tables in the PNO core 2 image:
    /// `DM(0xB02E8)`, 512 words per unit each side, and `DM(0xC06DF)`, the Ladder24 table.
    /// Needs the v1.66 update file (`NS4_OS_UPDATE_166`, `NS4_OS_UPDATES` or `NS4_WAVE_TABLES`).
    #[test]
    fn the_fitted_curves_stay_close_to_every_word_of_the_image_tables() {
        use crate::dsp_image::synth_words::{with_core, PNO_CORE2};
        let mut read = false;
        with_core(PNO_CORE2, |m| {
            read = true;
            let worst = |curve: &Curve, centre: u32, per_unit: i32| {
                (-per_unit..=per_unit)
                    .map(|i| {
                        let x = i as f32 / per_unit as f32;
                        (saturate(curve, x) - m.dmf(centre.wrapping_add_signed(i))).abs()
                    })
                    .fold(0.0_f32, f32::max)
            };
            let other = worst(&CURVE, 0x000B_02E8, 512);
            let ladder = worst(&LADDER_CURVE, 0x000C_06DF, 512);
            println!("worst error: other types {other}, Ladder24 {ladder}");
            assert!(other < 0.0054, "other types: {other}");
            assert!(ladder < 0.0026, "Ladder24: {ladder}");
        });
        if !read {
            nord_testskip::skip("needs the v1.66 update file (NS4_OS_UPDATE_166)");
        }
    }
}
