//! The range of the DSP's LFO stage (opt-in `--synth-lfo-unipolar`, `docs/research/synth-lfo-output.md`).
//!
//! PNO core 2 writes `DM(0xC1E37) = smooth(wave + 1) / 4` (Q31) with a bipolar wave, so the LFO
//! word runs `0..=0.5` and the cutoff term `512 * depth * lfo` only opens the filter from the
//! knob's cutoff: `0..=128 amount` semitones. The default law centres it on the knob and swings
//! `+/-128 amount` (`fw_cutoff_env.rs`, D326).

use super::fw_cutoff_env::{fw_hz_of_r, FW_LFO_DEPTH_FULL, FW_LFO_SEMITONES_PER_UNIT, FW_R_CLIP};
use crate::synth_types::LfoShape;

/// The wave value the pitch destination plays, as a factor on the full depth (default;
/// `--legacy-synth-lfo-pitch-unipolar` opts out).
///
/// VERIFIED: the offset word `DM(0xC13A9)` is 1 for every destination and wave except pitch with
/// the triangle, where it is 0 and the depth word is doubled, so both peak alike
/// (`data/synth-lfo-dest-words.csv`, `tools/lle_lfo_dest.py`, test
/// `only_the_triangle_pitches_both_ways`): the triangle swings `+-depth`, the other waves go from
/// the note up to `depth` (`docs/research/synth-lfo-pitch-range.md`).
pub(super) fn pitch_wave(shape: LfoShape, wave: f32, unipolar: bool) -> f32 {
    if unipolar && shape != LfoShape::Triangle {
        (1.0 + wave.clamp(-1.0, 1.0)) * 0.5
    } else {
        wave
    }
}

/// VERIFIED: the LFO word for a wave value `wave` in `-1..=1`, as a Q31 fraction. Code at pc
/// `0x1272a0..0x12732d` (offset word `DM(0xC13A9) = 1.0`, `FIX .. BY 29`) and the four probed
/// phases of `data/synth-lfo-output.csv` (`tools/lle_lfo_output.py`), max error 6.4e-6 of full scale (0.5).
pub fn fw_lfo_word(wave: f32) -> f32 {
    (1.0 + wave.clamp(-1.0, 1.0)) * 0.25
}

/// Semitones the DSP's LFO adds to the cutoff for a `kLFOAmt` knob `amount` (0..1).
pub(super) fn unipolar_semitones(amount: f32, wave: f32) -> f32 {
    FW_LFO_SEMITONES_PER_UNIT * (FW_LFO_DEPTH_FULL * amount.clamp(0.0, 1.0)) * fw_lfo_word(wave)
}

/// Cutoff in Hz after the unipolar LFO term, capped at the `R` clip.
pub(super) fn unipolar_cutoff_hz(hz: f32, amount: f32, wave: f32) -> f32 {
    (hz * (unipolar_semitones(amount, wave) / 12.0).exp2()).min(fw_hz_of_r(FW_R_CLIP))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_word_matches_the_probed_triangle() {
        let csv = include_str!("../../../../docs/research/data/synth-lfo-output.csv");
        let mut rows = 0;
        for line in csv.lines().skip(1) {
            let (phase, word) = line.split_once(',').unwrap();
            let phase = u32::from_str_radix(phase, 16).unwrap();
            let word = u32::from_str_radix(word, 16).unwrap();
            // the triangle stage `0x12538C`: `2 |phase + 2^30| - 1` of the signed phase
            let x = f64::from(phase.wrapping_add(1 << 30) as i32) / f64::from(1u32 << 31);
            let wave = (2.0 * x.abs() - 1.0) as f32;
            let want = f64::from(word) / f64::from(1u32 << 31);
            assert!((f64::from(fw_lfo_word(wave)) - want).abs() < 1e-5, "{line}");
            rows += 1;
        }
        assert_eq!(rows, 4);
    }

    #[test]
    fn a_layer_renders_brighter_only_with_the_flag() {
        use crate::synth::{LfoDestination, SynthLayer};
        // share of the energy in the first difference: a level change alone leaves it equal
        let brightness = |unipolar| {
            let mut s = SynthLayer::new(48_000.0);
            s.fw_lfo_unipolar = unipolar;
            s.lfo_dest = LfoDestination::FilterCutoff;
            s.lfo_amount = 0.4;
            s.lfo_rate_hz = 4.0;
            s.cutoff_hz = 131.0;
            s.note_on(60, 100);
            let x: Vec<f32> = (0..48_000).map(|_| s.render_frame()[0]).collect();
            let high: f32 = x.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
            high / x.iter().map(|v| v * v).sum::<f32>()
        };
        let (unipolar, centred) = (brightness(true), brightness(false));
        assert!(unipolar > centred, "{unipolar} {centred}");
    }

    #[test]
    fn only_the_triangle_pitches_both_ways() {
        let csv = include_str!("../../../../docs/research/data/synth-lfo-dest-words.csv");
        let rows: Vec<Vec<&str>> = csv
            .lines()
            .skip(1)
            .map(|l| l.split(',').collect())
            .collect();
        assert_eq!(rows.len(), 15);
        let word = |s: &str| u32::from_str_radix(s, 16).unwrap();
        let shapes = [
            ("Triangle", LfoShape::Triangle),
            ("Saw", LfoShape::Saw),
            ("SawDown", LfoShape::SawDown),
            ("Square", LfoShape::Square),
            ("SampleAndHold", LfoShape::SampleAndHold),
        ];
        let pitch = |name: &str| {
            rows.iter()
                .find(|r| r[0] == "OscPitch" && r[1] == name)
                .unwrap()
        };
        let triangle = word(pitch("Triangle")[4]);
        for (name, shape) in shapes {
            let (offset, depth) = (f32::from_bits(word(pitch(name)[2])), word(pitch(name)[4]));
            // peak of the term: depth word times the largest `wave + offset`
            let peak = u64::from(depth) * (1.0 + offset) as u64;
            assert_eq!(peak, u64::from(triangle), "{name}");
            let (low, high) = (pitch_wave(shape, -1.0, true), pitch_wave(shape, 1.0, true));
            assert_eq!(high, 1.0, "{name}");
            assert_eq!(low, if offset == 0.0 { -1.0 } else { 0.0 }, "{name}");
            assert_eq!(pitch_wave(shape, -0.3, false), -0.3);
        }
        assert!(rows
            .iter()
            .filter(|r| r[0] != "OscPitch")
            .all(|r| r[2] == "3f800000"));
    }

    #[test]
    fn the_pitch_range_is_the_default_with_a_legacy_opt_out() {
        use crate::render_opts::FirmwareOptions;
        assert!(FirmwareOptions::default().synth_lfo_pitch_unipolar);
        for flag in ["--legacy-synth-lfo-pitch-unipolar", "--legacy-all"] {
            let o = FirmwareOptions::from_args(&[flag.to_string()]).unwrap();
            assert!(!o.synth_lfo_pitch_unipolar, "{flag}");
        }
    }

    #[test]
    fn a_square_lfo_never_pitches_below_the_note_with_the_switch() {
        use crate::synth::{LfoDestination, SynthLayer};
        // positive-going zero crossings over one second, a low square LFO on the pitch
        let cycles = |unipolar| {
            let mut s = SynthLayer::new(48_000.0);
            s.fw_lfo_pitch_unipolar = unipolar;
            s.lfo_dest = LfoDestination::OscPitch;
            s.lfo_shape = LfoShape::Square;
            s.lfo_amount = 0.5;
            s.lfo_rate_hz = 2.0;
            s.note_on(60, 100);
            let x: Vec<f32> = (0..48_000).map(|_| s.render_frame()[0]).collect();
            x.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count()
        };
        let (up_only, both) = (cycles(true), cycles(false));
        assert!(up_only > both, "{up_only} {both}");
    }

    #[test]
    fn the_term_only_opens_the_filter_and_peaks_where_the_default_does() {
        assert_eq!(unipolar_semitones(0.37, -1.0), 0.0);
        let top = unipolar_semitones(0.37, 1.0);
        assert!((top - 128.0 * 0.37).abs() < 1e-3, "{top}");
        let default_top = super::super::fw_cutoff_env::fw_lfo_semitones(0.37, 1.0);
        assert!((top - default_top).abs() < 1e-3);
        let hz = super::super::fw_cutoff_env::fw_cutoff_hz_of_knob(39.0);
        assert_eq!(unipolar_cutoff_hz(hz, 0.37, -1.0), hz);
        assert!(unipolar_cutoff_hz(hz, 0.37, 0.0) > 3.9 * hz);
    }
}
