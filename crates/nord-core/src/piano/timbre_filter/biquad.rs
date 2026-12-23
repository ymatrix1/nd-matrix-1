//! One biquad section and its move from the firmware frame rate to the host rate.

use super::table::Words;

/// One section at the host rate (transposed direct form II).
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Biquad {
    pub(super) b0: f32,
    pub(super) b1: f32,
    pub(super) b2: f32,
    pub(super) a1: f32,
    pub(super) a2: f32,
}

impl Biquad {
    /// Moves a section designed at the firmware rate to another rate with the all-pass
    /// substitution `z^-1 = (k + w) / (1 + k w)`, `k = (1 - r) / (1 + r)`, `r = host / firmware`
    /// (bilinear map through the analog prototype: DC and Nyquist gains and stability are kept;
    /// `k = 0` at the firmware rate).
    pub(super) fn retuned(words: Words, k: f64) -> Self {
        let [b0, b1, a1, b2, a2] = words.map(f64::from);
        let k2 = k * k;
        let d0 = 1.0 - a1 * k - a2 * k2;
        Self {
            b0: ((b0 + b1 * k + b2 * k2) / d0) as f32,
            b1: ((2.0 * k * b0 + (1.0 + k2) * b1 + 2.0 * k * b2) / d0) as f32,
            b2: ((k2 * b0 + k * b1 + b2) / d0) as f32,
            a1: (-(2.0 * k - a1 * (1.0 + k2) - 2.0 * k * a2) / d0) as f32,
            a2: (-(k2 - a1 * k - a2) / d0) as f32,
        }
    }

    #[inline]
    pub(super) fn run(&self, x: f32, state: &mut [f32; 2]) -> f32 {
        let y = self.b0 * x + state[0];
        state[0] = self.b1 * x + self.a1 * y + state[1];
        state[1] = self.b2 * x + self.a2 * y;
        // decayed tails must not turn into denormals
        for s in state {
            if s.abs() < 1e-20 {
                *s = 0.0;
            }
        }
        y
    }
}

#[cfg(test)]
mod tests {
    use super::super::support::magnitude;
    use super::*;
    use crate::organ::FIRMWARE_FRAME_RATE_HZ;

    #[test]
    fn retuning_is_the_identity_at_the_firmware_rate_and_keeps_the_end_gains() {
        let words = [0.6, -1.0, 1.85, 0.41, -0.86];
        let same = Biquad::retuned(words, 0.0);
        assert_eq!([same.b0, same.b1, same.a1, same.b2, same.a2], words);
        let r = 48_000.0 / FIRMWARE_FRAME_RATE_HZ;
        let moved = Biquad::retuned(words, (1.0 - r) / (1.0 + r));
        for w in [0.0, std::f64::consts::PI] {
            let (a, b) = (magnitude(same, w), magnitude(moved, w));
            assert!((a - b).abs() < 1e-3 * a.max(1.0), "w {w}: {a} {b}");
        }
        // the bilinear map sends 1 kHz of the firmware rate to the matching host frequency
        let w_fw = std::f64::consts::TAU * 1000.0 / FIRMWARE_FRAME_RATE_HZ;
        let w_host = 2.0 * ((w_fw / 2.0).tan() / r).atan();
        let (a, b) = (magnitude(same, w_fw), magnitude(moved, w_host));
        assert!((a - b).abs() < 1e-4 * a, "{a} {b}");
    }
}
