//! The band of one voice, at the host rate.

use super::law::{self, Coefficients};
use super::tables::SampleEqTables;
use crate::cbin::SampleEqCurve;

/// EMPIRICAL: the DSP frame rate the firmware coefficients are made for
/// (`docs/research/dsp-frame-rate.md`).
pub(crate) const FRAME_RATE: f32 = 43_402.34;
/// EMPIRICAL: the DSP reads the tables four entries above the key: the running PNO core 2 loads
/// entry `key + 4` for 14 factory samples at keys 48, 60 and 72 (`lle_engine_run --rwatch`,
/// `fx-swept-bank-eq.md` s5). An older run read `key + 3` (`sample-style-chunk.md`); the cause of
/// the offset is not traced.
const INDEX_OFFSET: i32 = 4;

/// The peaking band of one `SAMPLES` voice: coefficients and the state of the two channels.
#[derive(Debug, Clone, Copy)]
pub(crate) struct VoiceEq {
    band_gain: f32,
    damping: f32,
    freq: f32,
    /// `[left, right]` of `(band, low)`.
    state: [(f32, f32); 2],
}

/// `f = 2 sin(w / 2)` moved from [`FRAME_RATE`] to `rate`, kept stable for damping `q`.
///
/// ASSUMED: the firmware has one rate. The centre frequency in Hz is kept and `q` is unchanged; at
/// the DSP rate the coefficient is the firmware's.
fn at_rate(freq: f32, q: f32, rate: f32) -> f32 {
    let w = 2.0 * (freq / 2.0).clamp(-1.0, 1.0).asin() * FRAME_RATE / rate.max(1.0);
    let f = 2.0 * (w.min(0.98 * std::f32::consts::PI) / 2.0).sin();
    // stable while f^2 + 2 f q < 4
    f.min(0.99 * ((q * q + 4.0).sqrt() - q))
}

impl VoiceEq {
    /// The band of `note` (the sounding key, octave included) at the key byte `g`; `no_dyn` is the
    /// SAMPLES No Dyn word. `None` when the sample's curve does nothing there.
    pub(crate) fn new(
        tables: &SampleEqTables,
        curve: &SampleEqCurve,
        note: i32,
        g: u8,
        no_dyn: bool,
        rate: f32,
    ) -> Option<Self> {
        let step = (note + INDEX_OFFSET).clamp(0, 127);
        let Coefficients {
            band_gain,
            damping,
            freq,
        } = law::coefficients(tables, curve, step, law::weight(g, no_dyn))?;
        Some(Self {
            band_gain,
            damping,
            freq: at_rate(freq, damping, rate),
            state: [(0.0, 0.0); 2],
        })
    }

    /// One sample of channel `ch` (0 left, 1 right): the dry input plus the band.
    #[inline]
    pub(crate) fn process(&mut self, ch: usize, x: f32) -> f32 {
        let (mut band, mut low) = self.state[ch];
        low += band * self.freq;
        let high = x - low - self.damping * band;
        band += high * self.freq;
        if !(band.is_finite() && low.is_finite()) {
            (band, low) = (0.0, 0.0);
        }
        self.state[ch] = (band, low);
        x + band * self.band_gain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eq(gain: i32, rate: f32) -> VoiceEq {
        let curve = SampleEqCurve {
            freq_hz: [1000; 3],
            gain_zero: [gain; 3],
            gain_full: [gain; 3],
            width: 0,
        };
        let t = SampleEqTables::synthetic();
        VoiceEq::new(&t, &curve, 61, 100, false, rate).unwrap()
    }

    /// Peak gain in dB over sines from 50 Hz to 8 kHz, and its frequency.
    fn peak(mut e: VoiceEq, rate: f32) -> (f32, f32) {
        let mut best = (0.0f32, 0.0f32);
        for k in 0..=80 {
            let hz = 50.0 * 160f32.powf(k as f32 / 80.0);
            e.state = [(0.0, 0.0); 2];
            let mut top = 0.0f32;
            for n in 0..(rate as usize / 4) {
                let y = e.process(0, (std::f32::consts::TAU * hz * n as f32 / rate).sin());
                if n > rate as usize / 8 {
                    top = top.max(y.abs());
                }
            }
            let db = 20.0 * top.log10();
            if db.abs() > best.0.abs() {
                best = (db, hz);
            }
        }
        best
    }

    #[test]
    fn boost_and_cut_peak_at_the_same_frequency_at_every_host_rate() {
        for gain in [120, -120] {
            let (db, hz) = peak(eq(gain, FRAME_RATE), FRAME_RATE);
            assert!(db.signum() == (gain as f32).signum() && db.abs() > 3.0);
            for rate in [44_100.0, 48_000.0, 96_000.0] {
                let (db2, hz2) = peak(eq(gain, rate), rate);
                assert!((db - db2).abs() < 1.0, "{rate}: {db} {db2}");
                assert!((hz2 / hz - 1.0).abs() < 0.15, "{rate}: {hz} {hz2}");
            }
        }
    }

    #[test]
    fn channels_keep_their_own_state_and_stay_finite() {
        let mut e = eq(120, 48_000.0);
        let a = e.process(0, 1.0);
        assert_eq!(e.process(1, 1.0), a);
        assert!(e.process(0, f32::INFINITY).is_infinite());
        assert!(e.process(0, 0.0).is_finite());
        assert!(at_rate(1.9, 3.7, 8_000.0) < 1.0);
    }
}
