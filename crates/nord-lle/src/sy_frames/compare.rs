//! The native prediction of the SY frame words: the decoded ring content of the note
//! (`sample_pcm::ring_pcm`), the engine's sinc kernels and the step of its pitch law.

use super::capture::{Interrupt, START_POSITION};
use nord_core::sinc::step_join::sy_step;
use nord_core::sinc::{ext40, key_rule::kernel_for_key, SincKernelSet};

/// Position word units per source frame (the frame index is in bits 25 and up).
/// VERIFIED: the resampler reads frame `pos >> 25` and phase `(pos >> 17) & 0xFF`
/// (`oracle_sy_voice.rs`, `engine_render_with_firmware_words_matches_the_oracle_frames`).
const UNITS: f64 = (1u64 << 25) as f64;
/// Tap of the kernel that sits on the interpolation position in `SincKernel::interpolate`.
const CENTER: i64 = 5;

/// The native side of one note.
#[derive(Clone, Copy, Debug)]
pub struct Native<'a> {
    /// Interleaved left / right ring frames of the stroke.
    pub pcm: &'a [f32],
    pub key: u8,
    /// Source frames per 43,402 Hz output frame (`native_step`).
    pub step: f64,
}

/// `sinc::step_join::sy_step`, the step of the native engine.
pub fn native_step(key: u8, root_key: u8, rate_hz: f64) -> f64 {
    sy_step(key.into(), root_key.into(), rate_hz)
}

/// Errors of the prediction over the compared interrupts.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Report {
    /// Interrupts compared (two frames each).
    pub interrupts: usize,
    /// Largest absolute frame word.
    pub peak: f32,
    /// Largest error of `[first frame, second frame]` in the DSP's 40 bit arithmetic.
    pub max_ext40: [f32; 2],
    /// The same with the engine's `f32` accumulation (`SincKernel::interpolate`).
    pub max_engine: [f32; 2],
    /// Largest error with positions taken from the native step, not the DSP's step word.
    pub max_native_position: f32,
    /// Interrupts whose position is not the start position plus the steps before it.
    pub position_breaks: usize,
    /// Interrupts whose kernel is not the engine's key rule.
    pub kernel_breaks: usize,
    /// Step word of the DSP and the native step in the same units.
    pub step_word: u32,
    pub native_step_units: f64,
    /// Source frames the native position has drifted from the DSP's at the last interrupt.
    pub drift_frames: f64,
}

/// Compares `interrupts` (from the start of the voice) with `native`.
pub fn compare(interrupts: &[Interrupt], native: &Native<'_>) -> Report {
    let set = SincKernelSet::new();
    let kernel = kernel_for_key(native.key);
    let mut r = Report {
        interrupts: interrupts.len(),
        step_word: interrupts.first().map_or(0, |i| i.step),
        native_step_units: native.step * UNITS,
        ..Report::default()
    };
    // unwrapped positions in frames: the DSP's (integer words) and the native engine's
    let mut dsp = i64::from(START_POSITION as i32);
    let mut expected = START_POSITION;
    let start = dsp as f64 / UNITS;
    for (n, i) in interrupts.iter().enumerate() {
        r.position_breaks += usize::from(i.position != expected);
        r.kernel_breaks += usize::from(i.kernel != kernel);
        let k = set.get(i.kernel.min(5));
        for half in 0..2 {
            // the second frame is read one step on (half of the position advance)
            let at_dsp = dsp as f64 / UNITS + half as f64 * f64::from(i.step) / UNITS;
            let at_native = start + (2 * n + half) as f64 * native.step;
            for ch in 0..2 {
                let got = i.words[2 * half + ch];
                let gain = i.gain[ch];
                let x = |p: f64| {
                    let first = p.floor() as i64;
                    let weights = k.weights(((p - p.floor()) * 256.0) as usize);
                    let tap = move |t: usize| {
                        usize::try_from(first + t as i64)
                            .ok()
                            .and_then(|j| native.pcm.get(2 * j + ch).copied())
                            .unwrap_or(0.0)
                    };
                    (weights, tap)
                };
                // the second word lost its low bit in the packed slice
                let trim = |v: f32| match half {
                    0 => v,
                    _ => f32::from_bits((v.to_bits() >> 1) << 1),
                };
                let (w, tap) = x(at_dsp);
                let exact = trim(ext40::mac_ext40(w, tap, gain, false, true));
                let (w2, tap2) = x(at_native);
                let drifted = trim(ext40::mac_ext40(w2, tap2, gain, false, true));
                // the engine's own routine, on a window that starts `CENTER` taps back
                let window: Vec<f32> = (0..w.len()).map(tap).collect();
                let phase = at_dsp - at_dsp.floor();
                let plain = k.interpolate(&window, CENTER as f64 + phase) * gain / k.cutoff();
                r.peak = r.peak.max(got.abs());
                r.max_ext40[half] = r.max_ext40[half].max((exact - got).abs());
                r.max_engine[half] = r.max_engine[half].max((trim(plain) - got).abs());
                r.max_native_position = r.max_native_position.max((drifted - got).abs());
            }
        }
        r.drift_frames = (start + (2 * n) as f64 * native.step - dsp as f64 / UNITS).abs();
        dsp += 2 * i64::from(i.step);
        expected = expected.wrapping_add(i.step.wrapping_mul(2));
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn interrupts(pcm: &[f32], step: u32, gain: f32) -> Vec<Interrupt> {
        let set = SincKernelSet::new();
        let k = set.get(2);
        let mut pos = i64::from(START_POSITION as i32);
        (0..50)
            .map(|_| {
                let mut words = [0.0; 4];
                for half in 0..2 {
                    let p = pos + half as i64 * i64::from(step);
                    let (first, phase) = (p >> 25, ((p >> 17) & 0xFF) as usize);
                    for ch in 0..2 {
                        let tap = |t: usize| {
                            usize::try_from(first + t as i64)
                                .ok()
                                .and_then(|j| pcm.get(2 * j + ch).copied())
                                .unwrap_or(0.0)
                        };
                        let v = ext40::mac_ext40(k.weights(phase), tap, gain, false, true);
                        words[2 * half + ch] = match half {
                            0 => v,
                            _ => f32::from_bits((v.to_bits() >> 1) << 1),
                        };
                    }
                }
                let i = Interrupt {
                    position: pos as u32,
                    step,
                    gain: [gain; 2],
                    kernel: 2,
                    words,
                };
                pos += 2 * i64::from(step);
                i
            })
            .collect()
    }

    #[test]
    fn matching_words_have_no_error_and_a_wrong_stroke_does() {
        let pcm: Vec<f32> = (0..400)
            .map(|n| ((n * 37 % 64) as f32 - 32.0) / 64.0)
            .collect();
        let step = 0x0180_0000;
        let ints = interrupts(&pcm, step, 2.0);
        let native = Native {
            pcm: &pcm,
            key: 60,
            step: 2.0 * f64::from(step) / UNITS / 2.0,
        };
        let r = compare(&ints, &native);
        assert_eq!(
            (r.interrupts, r.position_breaks, r.kernel_breaks),
            (50, 0, 0)
        );
        assert_eq!(r.max_ext40, [0.0, 0.0]);
        assert_eq!(r.max_native_position, 0.0);
        assert!(r.max_engine[0] < 1e-6 && r.peak > 0.1, "{r:?}");
        assert_eq!(f64::from(r.step_word), r.native_step_units);
        let other: Vec<f32> = pcm.iter().map(|v| -v).collect();
        let r = compare(
            &ints,
            &Native {
                pcm: &other,
                ..native
            },
        );
        assert!(r.max_ext40[0] > 0.1);
    }

    #[test]
    fn a_jump_and_another_kernel_are_counted() {
        let pcm = vec![0.0; 64];
        let mut ints = interrupts(&pcm, 0x100_0000, 1.0);
        ints[3].position += 1;
        ints[4].kernel = 0;
        let native = Native {
            pcm: &pcm,
            key: 60,
            step: 0.5,
        };
        let r = compare(&ints, &native);
        assert_eq!((r.position_breaks, r.kernel_breaks), (1, 1));
    }
}
