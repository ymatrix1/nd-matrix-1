//! Modal bank of the piano body: the soundboard, keybed and rim that a pedal knock shakes.
//!
//! Method: modal synthesis (one damped two-pole resonator per mode, excited by a contact-force
//! pulse), as in K. van den Doel and D. K. Pai, "The sounds of physical shapes", Presence 7(4),
//! 1998. A short pulse drives the high modes, a long one only the low ones, so the pedal speed
//! changes the timbre without any extra filter.

use super::noise::Rng;

/// Number of body modes.
pub(super) const MODES: usize = 12;

/// One body mode.
#[derive(Debug, Clone, Copy)]
pub(super) struct ModeSpec {
    pub hz: f32,
    pub t60_s: f32,
    /// Amplitude on pedal down, pedal up, soft-pedal shift and sostenuto.
    pub gain: [f32; 4],
}

const fn mode(hz: f32, t60_s: f32, gain: [f32; 4]) -> ModeSpec {
    ModeSpec { hz, t60_s, gain }
}

/// Body modes.
/// ASSUMED frequencies: structure modes near 38 (body), 95 and 330 (keybed), 100 (soundboard) and
/// 250 Hz (rim) are those Askenfelt reports for one grand (STL-QPSR 34(4), 1993, as summarised in
/// `docs/research/piano-pedal-noise-synthesis.md`); the others fill the roughly 22 Hz to
/// half-octave spacing of an upright soundboard (Ege, arXiv 1212.3068). Decays and gains are
/// chosen by hand, with down energy centred lower than up. A recording of an instrument's pedal
/// would confirm or replace them.
pub(super) const BODY_MODES: [ModeSpec; MODES] = [
    mode(38.0, 0.70, [0.45, 0.20, 0.10, 0.05]),
    mode(63.0, 0.60, [0.80, 0.35, 0.20, 0.10]),
    mode(78.0, 0.55, [1.00, 0.40, 0.25, 0.10]),
    mode(97.0, 0.45, [0.90, 0.60, 0.45, 0.20]),
    mode(131.0, 0.34, [0.55, 0.85, 0.70, 0.35]),
    mode(188.0, 0.26, [0.40, 1.00, 0.80, 0.55]),
    mode(249.0, 0.22, [0.30, 0.70, 0.60, 0.80]),
    mode(331.0, 0.18, [0.20, 0.45, 0.45, 1.00]),
    mode(447.0, 0.13, [0.14, 0.28, 0.35, 0.70]),
    mode(618.0, 0.10, [0.08, 0.16, 0.22, 0.45]),
    mode(905.0, 0.07, [0.05, 0.10, 0.14, 0.30]),
    mode(1490.0, 0.045, [0.03, 0.05, 0.06, 0.15]),
];

#[derive(Debug, Clone, Copy, Default)]
struct Mode {
    /// Cosine of the mode's angle and its pole radius when free, to rebuild `a1` and `a2`.
    cos: f32,
    r: f32,
    a1: f32,
    a2: f32,
    drive: f32,
    y1: f32,
    y2: f32,
    pan: [f32; 2],
}

/// Fixed-size resonator bank with a stereo position per mode.
#[derive(Debug, Clone)]
pub(super) struct Bank {
    modes: [Mode; MODES],
}

impl Bank {
    /// `rng` places the modes across the stereo field: the same seed gives the same body.
    pub(super) fn new(sample_rate: f32, rng: &mut Rng) -> Self {
        Self::with_modes(&BODY_MODES, sample_rate, rng)
    }

    /// A bank of other modes, placed in the stereo field the same way.
    pub(super) fn with_modes(specs: &[ModeSpec; MODES], sample_rate: f32, rng: &mut Rng) -> Self {
        let mut modes = [Mode::default(); MODES];
        for (m, spec) in modes.iter_mut().zip(specs) {
            let w = std::f32::consts::TAU * spec.hz.min(0.45 * sample_rate) / sample_rate;
            let r = (-6.907_755 / (spec.t60_s * sample_rate)).exp();
            // Constant-power pan; low modes stay near the centre, high ones spread.
            // ASSUMED: spread grows with frequency (hz / 600, kept in 0.15..0.8).
            let spread = (spec.hz / 600.0).clamp(0.15, 0.8);
            let angle = std::f32::consts::FRAC_PI_4 * (1.0 + spread * rng.bipolar());
            *m = Mode {
                cos: w.cos(),
                r,
                a1: 2.0 * r * w.cos(),
                a2: -r * r,
                // A unit-area pulse gives a sinusoid of amplitude 1.
                drive: w.sin(),
                y1: 0.0,
                y2: 0.0,
                pan: [angle.cos(), angle.sin()],
            };
        }
        Self { modes }
    }

    /// `force[i]` is the excitation of mode `i` for this sample.
    #[inline]
    pub(super) fn process(&mut self, force: &[f32; MODES]) -> [f32; 2] {
        let mut out = [0.0f32; 2];
        for (m, &x) in self.modes.iter_mut().zip(force) {
            let mut y = m.a1 * m.y1 + m.a2 * m.y2 + m.drive * x;
            if y.abs() < 1e-12 {
                y = 0.0;
            }
            m.y2 = m.y1;
            m.y1 = y;
            out[0] += y * m.pan[0];
            out[1] += y * m.pan[1];
        }
        out
    }

    /// Caps the decay of every mode at `t60_s` (dampers on the strings), or frees them (`None`).
    pub(super) fn damp(&mut self, t60_s: Option<f32>, sample_rate: f32) {
        let cap = t60_s.map_or(1.0, |t| (-6.907_755 / (t * sample_rate)).exp());
        for m in &mut self.modes {
            let r = m.r.min(cap);
            m.a1 = 2.0 * r * m.cos;
            m.a2 = -r * r;
        }
    }

    /// Stops every mode.
    pub(super) fn clear(&mut self) {
        for m in &mut self.modes {
            m.y1 = 0.0;
            m.y2 = 0.0;
        }
    }

    /// `true` while any mode still rings above about -120 dBFS.
    pub(super) fn ringing(&self) -> bool {
        self.modes
            .iter()
            .any(|m| m.y1.abs() > 1e-6 || m.y2.abs() > 1e-6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_ring_and_die_and_stay_finite() {
        let mut bank = Bank::new(48_000.0, &mut Rng::new(1));
        let mut force = [0.0f32; MODES];
        force[2] = 1.0;
        bank.process(&force);
        let force = [0.0f32; MODES];
        let mut peak = 0.0f32;
        for _ in 0..4800 {
            let [l, r] = bank.process(&force);
            assert!(l.is_finite() && r.is_finite());
            peak = peak.max(l.abs().max(r.abs()));
        }
        assert!(peak > 0.3 && peak < 1.5, "peak {peak}");
        for _ in 0..96_000 {
            bank.process(&force);
        }
        assert!(!bank.ringing());
    }

    #[test]
    fn damping_shortens_the_ring_and_freeing_restores_it() {
        let ring = |cap: Option<f32>, free_again: bool| {
            let mut bank = Bank::new(48_000.0, &mut Rng::new(1));
            let mut force = [0.0f32; MODES];
            force[0] = 1.0;
            bank.process(&force);
            bank.damp(cap, 48_000.0);
            if free_again {
                bank.damp(None, 48_000.0);
            }
            (0..24_000)
                .map(|_| bank.process(&[0.0; MODES])[0].abs())
                .skip(19_200)
                .fold(0.0f32, f32::max)
        };
        assert!(ring(Some(0.1), false) < 0.01 * ring(None, false));
        assert_eq!(ring(Some(0.1), true), ring(None, false));
    }

    #[test]
    fn down_sits_lower_than_up() {
        let centroid = |k: usize| {
            let (mut num, mut den) = (0.0, 0.0);
            for m in BODY_MODES {
                num += m.hz * m.gain[k];
                den += m.gain[k];
            }
            num / den
        };
        assert!(centroid(0) < centroid(1));
    }
}
