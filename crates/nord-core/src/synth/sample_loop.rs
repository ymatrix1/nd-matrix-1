//! The loop of a `SAMPLES` stroke as the SY chip plays it (default since D1769;
//! `--legacy-sample-loop` turns it off).
//!
//! VERIFIED (LLE, OS v1.66,
//! [synth-sample-loop-words](../../../../docs/research/synth-sample-loop-words.md) sections 6, 7):
//!
//! * The ring the resampler reads is continuous over the loop end: the loop start frames follow the
//!   last loop frame with no cross-fade, so the interpolation taps wrap with the loop.
//! * A stroke with a decay field `d > 0` loops too. From the loop start on, the voice level is
//!   multiplied by `1 - d * 2^-23` once per SY control pass, every two output frames of the chip.
//!
//! Port checks: `the_ring_reads_the_loop_start_frames_after_the_loop_end`,
//! `a_decaying_stroke_loops_and_fades_from_the_loop_start`; `tools/sample_loop_check.py` reruns
//! the LLE side.

use super::LoadedSynthSample;
use crate::sinc::SincKernel;

/// SY control passes per second. VERIFIED (LLE): one pass per audio interrupt of two frames at
/// 43,402.34375 Hz. Check: `the_time_constant_is_386_seconds_over_the_decay_field`.
const DECAY_PASS_HZ: f64 = 43_402.343_75 / 2.0;
/// Level under which a decaying head is silent and stops. ASSUMED (-120 dB): the firmware's voice
/// release of a faded loop was not traced.
const SILENT: f64 = 1e-6;

/// What one read head of a voice carries over its loop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct LoopHead {
    /// The voice level left by the decay.
    level: f64,
    /// Whether the head has passed the loop end at least once.
    wrapped: bool,
    /// Memo of the factor per output sample: decay field, output rate and factor.
    memo: (u16, f32, f64),
}

impl LoopHead {
    /// Carries the head to another zone, at `pos` of its recording. ASSUMED: the chip's voice
    /// slots play from note on, so a slot not yet at its loop start is as new, and one past it
    /// has not been seen to wrap (the next wrap marks it again).
    pub(super) fn enter(&mut self, zone: &LoadedSynthSample, pos: f64) {
        self.wrapped = false;
        if bounds(zone).is_none_or(|(ls, _)| pos < ls as f64) {
            *self = Self::default();
        }
    }
}

impl Default for LoopHead {
    fn default() -> Self {
        Self {
            level: 1.0,
            wrapped: false,
            memo: (0, 0.0, 1.0),
        }
    }
}

/// The level factor of one output sample at `rate` for the decay field `d`.
fn factor(d: u16, rate: f32) -> f64 {
    (1.0 - f64::from(d) * (-23f64).exp2()).powf(DECAY_PASS_HZ / f64::from(rate))
}

/// The loop a head plays: the stroke's sustain loop, else its decaying one.
pub(super) fn bounds(zone: &LoadedSynthSample) -> Option<(usize, usize)> {
    match (zone.loop_start, zone.loop_end) {
        (Some(ls), Some(le)) => Some((ls, le)),
        _ => zone.decay_loop.map(|(ls, _)| (ls, zone.pcm.len())),
    }
}

/// The output rate the factor of [`LoopHead`] is made for, and the head itself.
pub(super) struct HeadAt<'a> {
    pub head: &'a mut LoopHead,
    pub rate: f32,
}

impl HeadAt<'_> {
    /// Interpolates at `pos` inside the loop `ls..le` with taps that read what the ring holds.
    pub(super) fn interpolate(
        &self,
        kernel: &SincKernel,
        pcm: &[f32],
        pos: f64,
        (ls, le): (usize, usize),
    ) -> f32 {
        let last = pcm.len().saturating_sub(1) as isize;
        let (ls, le) = (ls as isize, le as isize);
        let wrapped = self.head.wrapped;
        kernel.interpolate_by(pos, |i| {
            let i = if i >= le {
                ls + (i - le) % (le - ls)
            } else if wrapped && i < ls {
                le - 1 - (ls - 1 - i) % (le - ls)
            } else {
                i
            };
            pcm.get(i.clamp(0, last) as usize).copied().unwrap_or(0.0)
        })
    }

    /// The gain of the output frame at `pos`, and the step of the level to the next one. `false`
    /// once the decay has left nothing to hear.
    pub(super) fn gain(&mut self, zone: &LoadedSynthSample, pos: f64) -> (f32, bool) {
        let gain = self.head.level as f32;
        let Some((start, d)) = zone.decay_loop else {
            return (gain, true);
        };
        if pos >= start as f64 {
            if (self.head.memo.0, self.head.memo.1) != (d, self.rate) {
                self.head.memo = (d, self.rate, factor(d, self.rate));
            }
            self.head.level *= self.head.memo.2;
        }
        (gain, self.head.level > SILENT)
    }

    pub(super) fn set_wrapped(&mut self) {
        self.head.wrapped = true;
    }
}

#[cfg(test)]
mod tests {
    use super::super::sample_osc::shared_sinc_kernels;
    use super::super::SynthLayer;
    use super::*;
    use crate::synth::SynthSampleSound;

    const RATE: f32 = 43_402.344;

    fn sound(pcm: &[f32], sustain: Option<(usize, usize)>) -> LoadedSynthSample {
        SynthSampleSound::new_synthetic("L", 60, pcm, RATE, sustain, 0).zones[0].clone()
    }

    fn play(zone: &LoadedSynthSample, frames: usize, fw: bool) -> (Vec<f32>, bool) {
        let kernels = shared_sinc_kernels();
        let (mut pos, mut active, mut head) = (0.0, true, LoopHead::default());
        let out = (0..frames)
            .map(|_| {
                let at = fw.then_some(HeadAt {
                    head: &mut head,
                    rate: RATE,
                });
                SynthLayer::render_sample_zone_stereo(
                    &kernels,
                    zone,
                    &mut pos,
                    0.5,
                    &mut active,
                    None,
                    false,
                    at,
                )
                .0
            })
            .collect();
        (out, active)
    }

    #[test]
    fn a_looped_stroke_wraps_as_one_periodic_signal() {
        // 16 frames of a period 16 sine behind an attack of zeros: the ring of the SY holds the
        // sine on and on, so every frame after the first wrap equals the one a period before.
        let mut pcm = vec![0.0f32; 32];
        pcm.extend((0..64).map(|i| (i as f32 * std::f32::consts::TAU / 16.0).sin()));
        let zone = sound(&pcm, Some((48, 96)));
        // half a frame a step, so the taps between two frames are read too
        let (fw, _) = play(&zone, 500, true);
        let (old, _) = play(&zone, 500, false);
        for i in 240..390 {
            assert!((fw[i] - fw[i + 96]).abs() < 1e-6, "frame {i}");
        }
        // the seam itself: the default reads past the loop end and differs there
        assert!((180..210).any(|i| (fw[i] - old[i]).abs() > 1e-3));
        assert_eq!(fw[..170], old[..170], "nothing differs before the seam");
    }

    #[test]
    fn the_ring_reads_the_loop_start_frames_after_the_loop_end() {
        // the loop is three periods of a sine, so a ring with no cross-fade plays what a long
        // recording of the same sine plays
        let sine = |frames: usize| {
            let mut pcm = vec![0.0f32; 32];
            pcm.extend((0..frames).map(|i| (i as f32 * std::f32::consts::TAU / 16.0).sin()));
            pcm
        };
        let (ring, _) = play(&sound(&sine(64), Some((48, 96))), 500, true);
        let (long, _) = play(&sound(&sine(512), None), 500, false);
        for i in 0..500 {
            assert!((ring[i] - long[i]).abs() < 1e-5, "frame {i}");
        }
    }

    #[test]
    fn a_decaying_stroke_loops_and_fades_from_the_loop_start() {
        let pcm = vec![0.5f32; 1000];
        let mut zone = sound(&pcm, None);
        zone.decay_loop = Some((900, 254));
        let (out, active) = play(&zone, 60_000, true);
        assert!(active);
        // flat up to the loop start, then `(1 - 254 / 2^23)` per two frames of the chip
        assert!((out[1_600] - out[1_000]).abs() < 1e-7);
        let pass = 1.0 - 254.0 / 8_388_608.0f64;
        let want = pass.powf((50_000.0 - 10_000.0) / 2.0);
        let got = f64::from(out[50_000] / out[10_000]);
        assert!((got / want - 1.0).abs() < 1e-3, "{got} against {want}");
        // the default plays to the end of the recording and stops
        let (old, active) = play(&zone, 3_000, false);
        assert!(!active && old[2_500] == 0.0);
    }

    #[test]
    fn a_faded_loop_stops_the_voice() {
        let mut zone = sound(&[0.5f32; 64], None);
        zone.decay_loop = Some((32, 60_000));
        let (out, active) = play(&zone, 40_000, true);
        assert!(!active);
        assert!(out[out.len() - 1].abs() < 1e-6);
    }

    #[test]
    fn the_time_constant_is_386_seconds_over_the_decay_field() {
        let per_second = factor(254, RATE).powf(f64::from(RATE));
        let tau = -1.0 / per_second.ln();
        assert!((tau - 386.5 / 254.0).abs() < 2e-3, "{tau}");
    }
}
