//! Seeded noise source and the small filters the pedal noise model shapes it with.

/// xorshift32 generator: deterministic for a seed, no allocation.
#[derive(Debug, Clone, Copy)]
pub(super) struct Rng(u32);

impl Rng {
    pub(super) fn new(seed: u32) -> Self {
        Self(if seed == 0 { 0x9E37_79B9 } else { seed })
    }

    /// Uniform in `[-1, 1]`.
    pub(super) fn bipolar(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    /// Gain of `+/- db` decibels, uniform in decibels.
    pub(super) fn gain_jitter(&mut self, db: f32) -> f32 {
        10.0f32.powf(self.bipolar() * db / 20.0)
    }
}

/// Band-pass made of a one-pole high-pass followed by a one-pole low-pass.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Band {
    hp_a: f32,
    lp_a: f32,
    hp_state: f32,
    lp_state: f32,
}

impl Band {
    pub(super) fn new(lo_hz: f32, hi_hz: f32, sample_rate: f32) -> Self {
        let pole = |hz: f32| {
            1.0 - (-std::f32::consts::TAU * hz.clamp(10.0, 0.49 * sample_rate) / sample_rate).exp()
        };
        Self {
            hp_a: pole(lo_hz),
            lp_a: pole(hi_hz),
            ..Self::default()
        }
    }

    pub(super) fn clear(&mut self) {
        self.hp_state = 0.0;
        self.lp_state = 0.0;
    }

    #[inline]
    pub(super) fn process(&mut self, x: f32) -> f32 {
        self.hp_state += self.hp_a * (x - self.hp_state);
        self.lp_state += self.lp_a * ((x - self.hp_state) - self.lp_state);
        // No denormals while a tail dies away.
        if self.hp_state.abs() < 1e-20 {
            self.hp_state = 0.0;
        }
        if self.lp_state.abs() < 1e-20 {
            self.lp_state = 0.0;
        }
        self.lp_state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_is_deterministic_and_bounded() {
        let (mut a, mut b) = (Rng::new(7), Rng::new(7));
        for _ in 0..1000 {
            let x = a.bipolar();
            assert_eq!(x, b.bipolar());
            assert!((-1.0..=1.0).contains(&x));
        }
    }

    #[test]
    fn band_passes_mid_and_rejects_dc_and_high() {
        let level = |hz: f32| {
            let mut band = Band::new(200.0, 1000.0, 48_000.0);
            (0..9600)
                .map(|i| band.process((std::f32::consts::TAU * hz * i as f32 / 48_000.0).sin()))
                .skip(4800)
                .fold(0.0f32, |m, y| m.max(y.abs()))
        };
        assert!(level(450.0) > 2.0 * level(20.0));
        assert!(level(450.0) > 2.0 * level(12_000.0));
    }
}
