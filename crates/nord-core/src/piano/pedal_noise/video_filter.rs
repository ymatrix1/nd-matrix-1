//! The fixed filters of a video voice: the low pass over its noise and the band-pass of a noise
//! band. No allocation, lock or I/O.

/// Band-pass stages of a noise band and the Q of each: together they pass a third octave.
/// EMPIRICAL: the filters `tools/pedal_noise_model.py` fits the band levels through.
pub(super) const STAGES: usize = 4;
const STAGE_Q: f32 = 2.35;

/// Low pass over a voice's noise: sixth order Butterworth. EMPIRICAL: the recording falls about
/// 30 dB from 2.5 to 4 kHz, which the bands alone smear into hiss.
const LOWPASS_HZ: f32 = 2800.0;
pub(super) const LOWPASS_Q: [f32; 3] = [0.5176, std::f32::consts::FRAC_1_SQRT_2, 1.9319];

/// One low-pass biquad.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Low {
    b0: f32,
    a1: f32,
    a2: f32,
    pub(super) s: [f32; 2],
}

impl Low {
    pub(super) fn new(q: f32, sample_rate: f32) -> Self {
        let w = std::f32::consts::TAU * LOWPASS_HZ.min(0.45 * sample_rate) / sample_rate;
        let alpha = w.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: (1.0 - w.cos()) / (2.0 * a0),
            a1: -2.0 * w.cos() / a0,
            a2: (1.0 - alpha) / a0,
            s: [0.0; 2],
        }
    }

    #[inline]
    pub(super) fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.s[0];
        self.s[0] = self.s[1] + 2.0 * self.b0 * x - self.a1 * y;
        self.s[1] = self.b0 * x - self.a2 * y;
        if self.s[0].abs() < 1e-20 {
            self.s = [0.0; 2];
        }
        y
    }
}

/// Equal band-pass biquads (0 dB at the centre).
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Pass {
    b0: f32,
    a1: f32,
    a2: f32,
    pub(super) s: [[f32; 2]; STAGES],
}

impl Pass {
    pub(super) fn new(hz: f32, sample_rate: f32) -> Self {
        let w = std::f32::consts::TAU * hz.min(0.45 * sample_rate) / sample_rate;
        let alpha = w.sin() / (2.0 * STAGE_Q);
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            a1: -2.0 * w.cos() / a0,
            a2: (1.0 - alpha) / a0,
            s: [[0.0; 2]; STAGES],
        }
    }

    #[inline]
    pub(super) fn process(&mut self, mut x: f32) -> f32 {
        for s in &mut self.s {
            let y = self.b0 * x + s[0];
            s[0] = s[1] - self.a1 * y;
            s[1] = -self.b0 * x - self.a2 * y;
            x = y;
        }
        x
    }

    /// Sum of the squared impulse response: the share of white noise power that passes.
    pub(super) fn energy(mut self, hz: f32, sample_rate: f32) -> f32 {
        let frames = (40.0 * sample_rate / hz) as usize;
        (0..frames)
            .map(|i| self.process(if i == 0 { 1.0 } else { 0.0 }))
            .map(|y| y * y)
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: f32 = 48_000.0;

    #[test]
    fn a_band_pass_keeps_its_centre_and_the_low_pass_keeps_dc() {
        let mut pass = Pass::new(1000.0, FS);
        let mut low = Low::new(LOWPASS_Q[1], FS);
        let (mut peak, mut dc) = (0.0f32, 0.0f32);
        for i in 0..4800 {
            let y = pass.process((std::f32::consts::TAU * 1000.0 * i as f32 / FS).sin());
            if i > 2400 {
                peak = peak.max(y.abs());
            }
            dc = low.process(1.0);
        }
        assert!((peak - 1.0).abs() < 0.01, "{peak}");
        assert!((dc - 1.0).abs() < 1e-3, "{dc}");
        let energy = Pass::new(1000.0, FS).energy(1000.0, FS);
        assert!(energy > 0.0 && energy < 0.1, "{energy}");
    }
}
