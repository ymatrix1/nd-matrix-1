//! The 1 ms fade-in of a Fast Atk note that starts inside the recording (`--sample-pitch fw`).
//!
//! VERIFIED (LLE run, `tools/sample_fade_check.py`,
//! [synth-sample-fast-fade](../../../../docs/research/synth-sample-fast-fade.md)): under
//! `kSmpDynamic` 2 and 3, on a sample that moves its start to `w2`, the ARM writes `1.0` to the
//! voice word `DM(0x92439)`. The SY takes the word down by `0x3D3CBACC` an interrupt, `x_n =
//! max(1 - n k, 0)`, and multiplies the voice by `1 - x_n^2`.

/// What the word goes down by each interrupt. VERIFIED: the word the SY sets at a voice start.
/// Check: `the_gain_follows_the_words_of_the_sy` (words read in the LLE).
const STEP_PER_PASS: f64 = f32::from_bits(0x3D3C_BACC) as f64;
/// SY interrupts per second: one for two frames at 43,402.34375 Hz.
const SY_PASS_HZ: f64 = 43_402.343_75 / 2.0;

/// What is left of a voice's fade-in: `x`, from 1 down to 0 (the default: no fade).
#[derive(Debug, Clone, Copy, Default)]
pub struct FadeIn(f32);

impl FadeIn {
    /// Scales one stereo frame at `rate` and counts it down.
    #[inline]
    pub(super) fn apply(&mut self, out: (f32, Option<f32>), rate: f32) -> (f32, Option<f32>) {
        if self.0 <= 0.0 {
            return out;
        }
        let step = STEP_PER_PASS * SY_PASS_HZ / f64::from(rate);
        self.0 = (self.0 - step as f32).max(0.0);
        let gain = 1.0 - self.0 * self.0;
        (gain * out.0, out.1.map(|r| gain * r))
    }
}

impl super::SynthLayer {
    /// The fade-in of a new note on zone `zone` of the loaded sample.
    pub(super) fn sample_fade_in(&self, zone: Option<usize>) -> FadeIn {
        let moves = zone
            .and_then(|z| self.sample_sound.as_ref()?.zones.get(z))
            .is_some_and(|z| z.fast_start.is_some_and(|frame| frame > 0));
        let on = self.sample_pitch_fw && self.sample_dynamics.fast_atk() && moves;
        FadeIn(if on { 1.0 } else { 0.0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::{SampleDynamics, SynthLayer, SynthSampleSound};
    use std::sync::Arc;

    #[test]
    fn the_gain_follows_the_words_of_the_sy() {
        // one engine frame an interrupt: the words read in the LLE after 1, 2, 13 and 20 of them
        let mut fade = FadeIn(1.0);
        let mut words = Vec::new();
        for _ in 0..22 {
            let (l, r) = fade.apply((1.0, Some(-1.0)), SY_PASS_HZ as f32);
            assert!((l - (1.0 - fade.0 * fade.0)).abs() < 1e-6 && r == Some(-l));
            words.push(fade.0);
        }
        for (pass, word) in [
            (1, 0x3F74_3453u32),
            (2, 0x3F68_68A6),
            (13, 0x3ECD_506E),
            (20, 0x3DA0_B3E8),
        ] {
            let want = f32::from_bits(word);
            assert!((words[pass - 1] - want).abs() < 1e-5, "{pass}");
        }
        assert_eq!(words[21], 0.0);
        assert_eq!(fade.apply((0.5, None), 48_000.0), (0.5, None));
    }

    #[test]
    fn it_lasts_one_millisecond_at_any_rate() {
        for rate in [44_100.0f32, 48_000.0, 96_000.0] {
            let mut fade = FadeIn(1.0);
            let mut frames = 0;
            while fade.apply((1.0, None), rate).0 < 1.0 {
                frames += 1;
            }
            let ms = f64::from(frames + 1) / f64::from(rate) * 1000.0;
            assert!((ms - 1.0).abs() < 0.03, "{rate}: {ms}");
        }
    }

    #[test]
    fn only_a_fast_attack_note_that_moves_its_start_fades_in() {
        let mut sound =
            SynthSampleSound::new_synthetic("Fade", 60, &[0.5; 4096], 48_000.0, None, 0);
        sound.zones[0].fast_start = Some(1920);
        let mut kept = sound.clone();
        kept.zones[0].fast_start = Some(0);
        let cases = [
            (sound.clone(), true, SampleDynamics::FastAtk, 1.0),
            (sound.clone(), true, SampleDynamics::NoDynFastAtk, 1.0),
            (sound.clone(), true, SampleDynamics::Natural, 0.0),
            (sound.clone(), false, SampleDynamics::FastAtk, 0.0),
            (kept, true, SampleDynamics::FastAtk, 0.0),
        ];
        for (sound, fw, dynamics, want) in cases {
            let mut layer = SynthLayer::new(48_000.0);
            layer.sample_pitch_fw = fw;
            layer.sample_dynamics = dynamics;
            layer.load_sample(Some(Arc::new(sound)));
            assert_eq!(layer.sample_fade_in(Some(0)).0, want);
        }
        assert_eq!(SynthLayer::new(48_000.0).sample_fade_in(None).0, 0.0);
    }
}
