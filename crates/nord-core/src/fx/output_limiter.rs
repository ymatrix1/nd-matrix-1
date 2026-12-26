//! Output safety limiter of one stereo pair (on by default, `--legacy-output-limiter` turns it
//! off; `docs/specs/output-limiter.md`).
//!
//! The hardware has no such stage: the firmware hard clips (`docs/research/master-stage-clamp.md`).
//! This is a deliberate deviation asked for by the owner. Zero latency: from the very frame that
//! would exceed the ceiling the gain falls over about a millisecond (the clamp holds the ceiling
//! meanwhile), is held, then returns to exactly 1.0. While the gain is 1.0 the frame is not
//! touched, so a signal that never reaches the ceiling is bit-identical. No allocation, lock or I/O.

/// ASSUMED: the ceiling is the level of the hard clamp it protects, plus or minus 1.0 (D338).
pub const CEILING: f32 = 1.0;

/// EMPIRICAL: time constant of the attack, 0.5 ms. An instant attack stepped the gain in one
/// frame, a click in the other channel of the pair (`click_sweep` on factory programs,
/// `docs/research/output-limiter-programs.md`). Confirm by ear.
const ATTACK_SECONDS: f32 = 0.0005;

/// ASSUMED: time the reduced gain is held after the last over, 20 ms (about half a period of the
/// lowest piano key, so bass does not modulate the gain). Confirm by ear.
const HOLD_SECONDS: f32 = 0.020;

/// ASSUMED: time constant of the release, 100 ms. Confirm by ear.
const RELEASE_SECONDS: f32 = 0.100;

/// ASSUMED: a released gain this close to 1.0 (0.009 dB) snaps to exactly 1.0, so the output
/// becomes bit-identical again.
const UNITY_SNAP: f32 = 1.0e-3;

/// Linked stereo peak limiter.
#[derive(Debug, Clone, Copy)]
pub struct OutputLimiter {
    /// Gain applied, following `target` down over [`ATTACK_SECONDS`].
    gain: f32,
    /// Gain the envelope asks for: drops at once, held, then released.
    target: f32,
    attack: f32,
    hold: u32,
    hold_frames: u32,
    release: f32,
}

impl OutputLimiter {
    pub fn new(sample_rate: f32) -> Self {
        let fs = sample_rate.max(1.0);
        Self {
            gain: 1.0,
            target: 1.0,
            attack: 1.0 - (-1.0 / (ATTACK_SECONDS * fs)).exp(),
            hold: 0,
            hold_frames: (HOLD_SECONDS * fs) as u32,
            release: 1.0 - (-1.0 / (RELEASE_SECONDS * fs)).exp(),
        }
    }

    /// Gain applied to the last frame; 1.0 when the limiter is not acting.
    #[cfg(test)]
    pub fn gain(&self) -> f32 {
        self.gain
    }

    /// Forgets the gain reduction (the stage is bypassed: an old peak must not come back).
    #[inline]
    pub fn reset(&mut self) {
        self.gain = 1.0;
        self.target = 1.0;
        self.hold = 0;
    }

    /// Limits one frame. `headroom[i]` is the gain applied to channel `i` after this stage (the
    /// output trim; below 1 counts as 1), so that `|out[i]| * headroom[i]` never exceeds
    /// [`CEILING`]. The gain reduction is shared by both channels.
    #[inline]
    pub fn process(&mut self, frame: [f32; 2], headroom: [f32; 2]) -> [f32; 2] {
        let limit = headroom.map(|h| CEILING / h.max(1.0));
        // a NaN or infinite sample is left to the clamp behind the limiter
        let mut need = 1.0f32;
        for (x, lim) in frame.into_iter().zip(limit) {
            if x.abs() > lim && x.is_finite() {
                need = need.min(lim / x.abs());
            }
        }
        if need < 1.0 && need <= self.target {
            self.target = need;
            self.hold = self.hold_frames;
        } else if self.target < 1.0 {
            if self.hold > 0 {
                self.hold -= 1;
            } else {
                self.target += (1.0 - self.target) * self.release;
                if 1.0 - self.target < UNITY_SNAP {
                    self.target = 1.0;
                }
            }
            self.target = self.target.min(need);
        }
        self.gain = if self.target < self.gain {
            self.gain + (self.target - self.gain) * self.attack
        } else {
            self.target
        };
        if self.gain == 1.0 {
            return frame;
        }
        // The clamp holds the ceiling while the gain is still falling.
        [0, 1].map(|i| (frame[i] * self.gain).clamp(-limit[i], limit[i]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: f32 = 48_000.0;

    fn bits(f: [f32; 2]) -> [u32; 2] {
        f.map(f32::to_bits)
    }

    #[test]
    fn a_signal_within_the_ceiling_is_returned_bit_for_bit() {
        let mut lim = OutputLimiter::new(FS);
        for n in 0..4096 {
            let x = (n as f32 * 0.013).sin();
            let f = [x, -0.5 * x];
            assert_eq!(bits(lim.process(f, [1.0; 2])), bits(f), "frame {n}");
        }
        assert_eq!(
            bits(lim.process([CEILING, -CEILING], [1.0; 2])),
            bits([1.0, -1.0])
        );
        assert_eq!(lim.gain(), 1.0);
    }

    #[test]
    fn never_exceeds_the_ceiling_and_keeps_the_stereo_ratio() {
        let mut lim = OutputLimiter::new(FS);
        for n in 0..48_000u32 {
            let x = (n as f32 * 0.057).sin() * (1.0 + (n % 7000) as f32 / 900.0);
            let [l, r] = lim.process([x, 0.25 * x], [1.0; 2]);
            assert!(l.abs() <= CEILING && r.abs() <= CEILING, "{n}: {l} {r}");
            // linked: the quiet channel follows the same gain (the loud one may be clamped)
            assert!(
                (r - 0.25 * x * lim.gain()).abs() < 1e-6,
                "linked gain at {n}"
            );
        }
    }

    #[test]
    fn a_steady_over_is_scaled_not_flattened() {
        // Once the first peak has set the gain, a 2.0 sine comes out as a sine at the ceiling.
        let mut lim = OutputLimiter::new(FS);
        let sine = |n: u32| 2.0 * (n as f32 * 0.0576).sin();
        let mut at_ceiling = 0;
        for n in 0..9600 {
            let [l, _] = lim.process([sine(n), 0.0], [1.0; 2]);
            if n > 4800 {
                at_ceiling += u32::from(l.abs() > 0.9999);
                assert!((l - sine(n) * lim.gain()).abs() < 5e-3);
            }
        }
        assert!((lim.gain() - 0.5).abs() < 2e-3, "{}", lim.gain());
        assert!(
            at_ceiling < 100,
            "{at_ceiling} frames pinned to the ceiling"
        );
    }

    #[test]
    fn the_gain_returns_to_exactly_one_and_the_output_is_exact_again() {
        let mut lim = OutputLimiter::new(FS);
        for _ in 0..480 {
            lim.process([4.0, 0.0], [1.0; 2]);
        }
        assert!((lim.gain() - 0.25).abs() < 1e-6);
        let reduced = lim.gain();
        let quiet = [0.3, -0.3];
        let held = (HOLD_SECONDS * FS) as usize;
        for _ in 0..held {
            lim.process(quiet, [1.0; 2]);
            assert_eq!(lim.gain(), reduced, "held");
        }
        let mut frames = 0;
        while lim.gain() < 1.0 {
            lim.process(quiet, [1.0; 2]);
            frames += 1;
            assert!(frames < FS as usize, "does not converge");
        }
        assert_eq!(bits(lim.process(quiet, [1.0; 2])), bits(quiet));
    }

    #[test]
    fn headroom_leaves_room_for_a_later_boost() {
        let mut lim = OutputLimiter::new(FS);
        let first = lim.process([0.9, 0.0], [2.0, 1.0])[0];
        assert_eq!(first * 2.0, CEILING, "the clamp holds while the gain falls");
        let mut l = first;
        for _ in 0..480 {
            l = lim.process([0.9, 0.0], [2.0, 1.0])[0];
        }
        assert!((l * 2.0 - CEILING).abs() < 1e-6, "{l}");
        // A cut after the stage does not raise the limit above the ceiling.
        let mut cut = OutputLimiter::new(FS);
        assert_eq!(cut.process([1.5, 0.0], [0.5; 2])[0], CEILING);
    }

    #[test]
    fn a_peak_on_one_channel_does_not_step_the_other() {
        let mut lim = OutputLimiter::new(FS);
        let mut last = lim.process([0.8, 0.5], [1.0; 2])[0];
        for _ in 0..200 {
            let [l, r] = lim.process([0.8, 2.0], [1.0; 2]);
            assert!(r <= CEILING);
            assert!(last - l < 0.8 * 0.5 * 0.05, "step of {}", last - l);
            last = l;
        }
        assert!((last - 0.4).abs() < 1e-3, "{last}");
    }

    #[test]
    fn a_boost_on_a_quiet_channel_does_not_lower_the_other() {
        let mut lim = OutputLimiter::new(FS);
        assert_eq!(lim.process([0.5, 0.0], [1.0, 3.98]), [0.5, 0.0]);
        assert_eq!(lim.gain(), 1.0);
    }

    #[test]
    fn reset_forgets_an_old_peak() {
        let mut lim = OutputLimiter::new(FS);
        for _ in 0..480 {
            lim.process([4.0, 0.0], [1.0; 2]);
        }
        lim.reset();
        assert_eq!(lim.process([0.5, 0.5], [1.0; 2]), [0.5, 0.5]);
    }

    #[test]
    fn non_finite_input_does_not_stick_the_gain() {
        let mut lim = OutputLimiter::new(FS);
        assert!(lim.process([f32::NAN, 0.5], [1.0; 2])[0].is_nan());
        assert_eq!(
            lim.process([f32::INFINITY, 0.0], [1.0; 2])[0],
            f32::INFINITY
        );
        assert_eq!(lim.gain(), 1.0);
    }
}
