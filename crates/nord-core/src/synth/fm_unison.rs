//! FM Unison (`SynthLayer::fm_unison`, OQ80, opt-in): detuned, panned copies of the FM voice.
//!
//! VERIFIED (run, `docs/research/synth-fm-unison.md`): on an FM program the ARM writes the ratio
//! pairs of `synth_tables::UNISON_VOICES` bit for bit, the pan weights 0.92388 / 0.38268, and a
//! level word of 0.25 (2 voices) or 0.25 / sqrt(2) (4 voices) against 0.25 for one voice. The values are checked against the committed LLE capture of the
//! Unison words by `the_fm_unison_values_are_the_captured_unison_words`.
//! ASSUMED: the copies are copies of the two-operator placeholder, not of the firmware FM stage,
//! and they reuse the analog side assignment.
//! EMPIRICAL: they start in phase (`voice_alloc.rs`); spread start phases read 12 to 23 dB wider
//! than the LLE (`synth-fm-unison.md`, "Start phases").

use super::dsp::unison_pan;
use super::SynthVoice;
use crate::phase_wrap::wrap_pos;
use crate::synth_tables::{UnisonVoice, UNISON_WEAK_CHANNEL_GAIN};

/// Modulator state of the partner voices; their carrier phase is `SynthVoice::uni_phase`.
#[derive(Debug, Clone, Copy, Default)]
pub struct FmUnisonState {
    mod_phase: [f32; 4],
    op3_phase: [f32; 4],
    feedback: [f32; 4],
}

/// Depth controls of the placeholder FM voice, the same for every partner.
#[derive(Debug, Clone, Copy)]
pub(super) struct FmDepths {
    pub feedback: f32,
    pub sub: f32,
    pub env: f32,
    pub amount: f32,
}

/// Phase steps of the unison-free voice: carrier, modulator and sub modulator ratios.
#[derive(Debug, Clone, Copy)]
pub(super) struct FmSteps {
    pub dt: f32,
    pub ratio: f32,
    pub sub_ratio: f32,
}

/// Per-voice level against one voice (the captured level words, see the module doc).
fn voice_gain(count: usize) -> f32 {
    if count > 2 {
        std::f32::consts::FRAC_1_SQRT_2
    } else {
        1.0
    }
}

/// One stereo sample of the `voices` partners; advances their phases.
pub(super) fn render(
    v: &mut SynthVoice,
    voices: &[UnisonVoice],
    depths: FmDepths,
    steps: FmSteps,
) -> (f32, f32) {
    use std::f32::consts::TAU;
    let weak = UNISON_WEAK_CHANNEL_GAIN;
    let norm = voice_gain(voices.len()) / (1.0 + weak * weak).sqrt();
    let dyn_env = (1.0 - depths.env) + depths.env * v.mod_env;
    let mut acc = (0.0f32, 0.0f32);
    for (k, voice) in voices.iter().enumerate().take(4) {
        let s = &mut v.fm_uni;
        let op3 = (TAU * s.op3_phase[k]).sin();
        let fb = depths.feedback * 1.8 * s.feedback[k];
        let m = (TAU * s.mod_phase[k] + fb + depths.sub * 3.5 * op3).sin();
        s.feedback[k] = 0.5 * (s.feedback[k] + m);
        let t = v.uni_phase[k];
        let y = (TAU * t + 4.0 * depths.amount * dyn_env * m).sin();
        let dt = (steps.dt * voice.ratio).clamp(1e-5, 0.49);
        v.uni_phase[k] = wrap_pos(t + dt, 1.0);
        s.mod_phase[k] = wrap_pos(s.mod_phase[k] + steps.ratio * dt, 1.0);
        s.op3_phase[k] = wrap_pos(s.op3_phase[k] + steps.sub_ratio * dt, 1.0);
        let (gl, gr) = unison_pan(voice.strong_left, weak, norm);
        acc.0 += y * gl;
        acc.1 += y * gr;
    }
    acc
}

#[cfg(test)]
mod tests {
    use super::super::{SynthLayer, SynthOscMode};

    fn render(unison: u8, fm_unison: bool) -> Vec<[f32; 2]> {
        let mut s = SynthLayer::new(48_000.0);
        s.osc_mode = SynthOscMode::Fm;
        s.filter_on = false;
        s.fm_amount = 0.4;
        s.unison = unison;
        s.fm_unison = fm_unison;
        s.note_on(60, 100);
        (0..48_000).map(|_| s.render_frame()).collect()
    }

    #[test]
    fn fm_unison_is_opt_in_and_stereo() {
        assert!(!SynthLayer::new(48_000.0).fm_unison);
        // Off: FM ignores Unison, as before.
        assert_eq!(render(3, false), render(0, false));
        let on = render(3, true);
        assert!(on.iter().any(|f| (f[0] - f[1]).abs() > 1e-3));
        assert!(on.iter().all(|f| f[0].is_finite() && f[1].is_finite()));
        // Unison off renders the same with the flag on.
        assert_eq!(render(0, true), render(0, false));
    }

    #[test]
    fn the_copies_start_in_phase() {
        // side over mid of the first 10 ms: in phase copies have hardly drifted apart
        let frames = render(1, true);
        let energy = |sign: f32| {
            frames[..480]
                .iter()
                .map(|f| (f[0] + sign * f[1]).powi(2))
                .sum::<f32>()
        };
        assert!(energy(-1.0) < 0.01 * energy(1.0));
    }

    #[test]
    fn four_voices_are_scaled_by_one_over_root_two() {
        assert_eq!(super::voice_gain(2), 1.0);
        assert!((super::voice_gain(4) - 0.5f32.sqrt()).abs() < 1e-7);
    }

    #[test]
    fn the_fm_unison_values_are_the_captured_unison_words() {
        use crate::synth::fw_wave_words::WaveWords;
        use crate::synth_tables::UNISON_VOICES;
        let one = WaveWords::for_unison(0).gain;
        assert_eq!(one, 0.25);
        for (unison, count) in [(1u8, 2usize), (2, 4), (3, 4)] {
            let w = WaveWords::for_unison(unison);
            let mut got: Vec<u32> = w.ratios[..count / 2]
                .iter()
                .flatten()
                .map(|r| r.to_bits())
                .collect();
            let mut want: Vec<u32> = UNISON_VOICES[usize::from(unison)][..count]
                .iter()
                .map(|v| v.ratio.to_bits())
                .collect();
            got.sort_unstable();
            want.sort_unstable();
            assert_eq!(got, want, "unison {unison}");
            assert!((super::voice_gain(count) * one - w.gain).abs() < 1e-7);
            assert!((w.own[0] - 0.923_88).abs() < 5e-6 && (w.cross[0] - 0.382_68).abs() < 5e-6);
        }
    }
    /// The ARM's words of FM strip type 49 (`synth-p-words.csv`, `p_unison.rs`): ratio pairs of
    /// `UNISON_VOICES`, pan weights `cos` / `sin(pi / 8)`, level against one voice.
    #[test]
    fn ratios_weights_and_level_equal_the_arm_capture() {
        let words = crate::synth::p_unison::stage_unison(49).expect("FM type");
        for (unison, mix) in words.mix.iter().enumerate().skip(1) {
            let count = crate::synth_tables::UNISON_VOICE_COUNT[unison];
            let ratios: Vec<u32> = mix.ratios.iter().flatten().map(|r| r.to_bits()).collect();
            for v in &crate::synth_tables::UNISON_VOICES[unison][..count] {
                assert!(ratios.contains(&v.ratio.to_bits()), "unison {unison}");
            }
            let (cos, sin) = (0.923_879_5f32, 0.382_683_43f32);
            assert!((mix.own[0][0] - cos).abs() < 2e-7);
            assert!((mix.cross[0][0] - sin).abs() < 2e-7);
            assert!(
                (super::voice_gain(count) - mix.gain).abs() < 1e-6,
                "unison {unison}"
            );
        }
    }
}
