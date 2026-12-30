//! Host rate independence of the firmware stages with a recurrence per output sample (D1600).
//!
//! The noise generator, the MISC pink and low-pass stages and the SUPER 2..4 hold and biquads
//! advance once per sample. Stepped once per host sample their sequence, spectrum and corner
//! frequencies move with the host rate (a factory program with PURE noise into a 52 Hz ladder
//! was 3.3 dB low at 44.1 kHz and 4.7 dB low at 96 kHz, `docs/research/host-rate-census.md`).
//! Off 48 kHz these stages therefore run at [`CANON_RATE_HZ`] and a windowed sinc reads them at
//! the host's sample positions. A 48 kHz host never enters this module, so its output is
//! unchanged.
//!
//! The source is synthetic, so the converter generates its own lookahead: host sample `n` is the
//! canonical stream at position `n * 48000 / fs`, with no latency. Real time: the ring is part of
//! the layer (one per voice lane, preallocated, off the voice value) and the taps are built by
//! [`prepare`] at layer construction.

use std::sync::OnceLock;

use super::super::fw_sine_hp::coef_at;
use super::super::p_stage_words::StageWords;
use super::{FwStage, FwStageState};

use crate::fx::{blackman, sinc, CANON_RATE_HZ};

/// Taps on each side of the read position, in canonical samples.
const HALF: usize = 16;
/// Ring length: exactly the taps of one read.
const RING: usize = 2 * HALF;
/// Sub-sample phases of the table (one extra row closes the interval).
const PHASES: usize = 256;
/// ASSUMED converter shape, not a hardware value: cut-off relative to the 24 kHz Nyquist of the
/// canonical stream (21.6 kHz, below the 22.05 kHz of a 44.1 kHz host). Checked by the tests
/// below.
const CUTOFF: f64 = 0.9;

type Taps = [[f32; RING]; PHASES + 1];

fn taps() -> &'static Taps {
    static T: OnceLock<Box<Taps>> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = Box::new([[0.0f32; RING]; PHASES + 1]);
        for (p, row) in t.iter_mut().enumerate() {
            let frac = p as f64 / PHASES as f64;
            let mut sum = 0.0f64;
            let mut w = [0.0f64; RING];
            for (i, w) in w.iter_mut().enumerate() {
                let x = frac + (HALF - 1) as f64 - i as f64;
                *w = sinc(CUTOFF * x) * blackman(x / HALF as f64);
                sum += *w;
            }
            // unit gain at DC for every phase
            for (d, w) in row.iter_mut().zip(w) {
                *d = (w / sum) as f32;
            }
        }
        t
    })
}

/// Builds the taps (allocates once per process); call outside the audio thread.
pub(in crate::synth) fn prepare() {
    let _ = taps();
}

/// The host rate as the stages use it; `step == 1.0` for a 48 kHz host.
#[derive(Debug, Clone, Copy)]
pub(in crate::synth) struct HostRate {
    /// Canonical samples per host sample.
    step: f32,
    /// Output high pass coefficient at the host rate.
    hp_coef: f32,
}

impl HostRate {
    #[inline]
    pub(in crate::synth) fn of(fs: f32) -> Self {
        let step = CANON_RATE_HZ / fs;
        Self {
            step,
            hp_coef: coef_at(step),
        }
    }
}

/// Whether `stage` advances a recurrence once per sample and so runs at 48 kHz off that rate.
fn runs_at_canon_rate(stage: FwStage) -> bool {
    matches!(
        stage,
        FwStage::Noise | FwStage::MiscPink | FwStage::MiscLowpass | FwStage::Super24(_)
    )
}

impl FwStageState {
    /// The host sample of `stage` as the lanes `(x, y)`: [`Self::sample`], or
    /// [`Self::sample_words`] with `words`, meaning the same at every host rate. `ring` belongs
    /// to this state and restarts with it.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(in crate::synth) fn sample_at(
        &mut self,
        ring: &mut HostRing,
        rate: HostRate,
        stage: FwStage,
        (t, dt, freq_hz): (f32, f32, f32),
        ctrl: f32,
        words: Option<&StageWords>,
    ) -> (f32, f32) {
        let native = |s: &mut Self, dt: f32| match words {
            Some(w) => s.sample_words(stage, t, dt, freq_hz, ctrl, w),
            None => {
                let y = s.sample(stage, t, dt, freq_hz, ctrl);
                (y, y)
            }
        };
        if rate.step == 1.0 || !runs_at_canon_rate(stage) {
            self.hp_coef = rate.hp_coef;
            return native(self, dt);
        }
        // the canonical stream takes the 48 kHz coefficient (MISC pink ends in the high pass)
        self.hp_coef = coef_at(1.0);
        let canon_dt = (dt / rate.step).min(0.49);
        while ring.wants() {
            let f = native(self, canon_dt);
            ring.push(f);
        }
        ring.read(rate.step)
    }
}

/// The last [`RING`] canonical stereo samples of one stage and the host read position.
#[derive(Debug, Clone, Copy)]
pub(in crate::synth) struct HostRing {
    buf: [[f32; 2]; RING],
    n_in: u64,
    pos: f64,
}

impl Default for HostRing {
    fn default() -> Self {
        Self {
            buf: [[0.0; 2]; RING],
            n_in: 0,
            pos: 0.0,
        }
    }
}

impl HostRing {
    /// Whether another canonical sample is needed before [`Self::read`].
    #[inline]
    fn wants(&self) -> bool {
        self.n_in <= self.pos as u64 + HALF as u64
    }

    #[inline]
    fn push(&mut self, f: (f32, f32)) {
        self.buf[self.n_in as usize % RING] = [f.0, f.1];
        self.n_in += 1;
    }

    /// The host sample at the read position, which then advances by `step`.
    #[inline]
    fn read(&mut self, step: f32) -> (f32, f32) {
        let base = self.pos as u64;
        let x = (self.pos - base as f64) * PHASES as f64;
        let p = (x as usize).min(PHASES - 1);
        let a = (x - p as f64) as f32;
        let t = taps();
        let mut acc = [0.0f32; 2];
        // tap i reads canonical sample base - (HALF - 1) + i; earlier than the first is silence
        let first = (HALF - 1).saturating_sub(base as usize);
        // one index over two adjacent phases and the ring
        #[allow(clippy::needless_range_loop)]
        for i in first..RING {
            let m = (base + i as u64 + 1 - HALF as u64) as usize % RING;
            let w = t[p][i] + a * (t[p + 1][i] - t[p][i]);
            acc[0] += w * self.buf[m][0];
            acc[1] += w * self.buf[m][1];
        }
        self.pos += f64::from(step);
        (acc[0], acc[1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sine of `hz` generated at the canonical rate and read at `host`.
    fn read_sine(host: f32, hz: f64, n: usize) -> Vec<f32> {
        let (mut ring, mut k) = (HostRing::default(), 0u64);
        let step = HostRate::of(host).step;
        (0..n)
            .map(|_| {
                while ring.wants() {
                    let t = k as f64 / f64::from(CANON_RATE_HZ);
                    let y = (std::f64::consts::TAU * hz * t).sin() as f32;
                    ring.push((y, -y));
                    k += 1;
                }
                let (l, r) = ring.read(step);
                assert_eq!(l, -r);
                l
            })
            .collect()
    }

    #[test]
    fn a_sine_is_read_at_the_host_positions_without_delay() {
        for host in [44_100.0f32, 88_200.0, 96_000.0, 192_000.0] {
            for hz in [100.0, 1_000.0, 10_000.0, 16_000.0] {
                let out = read_sine(host, hz, 4_000);
                for (n, got) in out.iter().enumerate().skip(100) {
                    let want = (std::f64::consts::TAU * hz * n as f64 / f64::from(host)).sin();
                    assert!(
                        (f64::from(*got) - want).abs() < 0.01,
                        "{host} {hz} {n}: {got} {want}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_ring_holds_exactly_the_taps_of_one_read() {
        let (mut ring, mut k) = (HostRing::default(), 0u64);
        for n in 0..500 {
            while ring.wants() {
                ring.push((k as f32, 0.0));
                k += 1;
            }
            assert_eq!(k, (f64::from(n) * 0.5) as u64 + HALF as u64 + 1);
            ring.read(0.5);
        }
    }

    #[test]
    fn a_48_khz_host_steps_by_exactly_one() {
        assert_eq!(HostRate::of(48_000.0).step, 1.0);
        assert_eq!(HostRate::of(48_000.0).hp_coef, coef_at(1.0));
    }

    /// RMS in dB of the band below `hz`: a 4th order one-pole cascade, the same corner in Hz at
    /// every rate, over one second.
    fn low_band_db(x: &[f32], fs: f32, hz: f32) -> f32 {
        let a = (-std::f32::consts::TAU * hz / fs).exp();
        let mut z = [0.0f32; 4];
        let mut acc = 0.0f64;
        for v in x {
            let mut y = *v;
            for z in &mut z {
                *z = y + a * (*z - y);
                y = *z;
            }
            acc += f64::from(y * y);
        }
        10.0 * (acc / x.len() as f64).log10() as f32
    }

    fn stage(stage: FwStage, fs: f32, convert: bool) -> Vec<f32> {
        let (mut s, mut ring) = (FwStageState::default(), HostRing::default());
        let rate = HostRate::of(if convert { fs } else { 48_000.0 });
        let dt = 220.0 / fs;
        (0..fs as usize)
            .map(|_| {
                let note = (0.0, dt, 220.0);
                s.sample_at(&mut ring, rate, stage, note, 0.5, None).0
            })
            .collect()
    }

    /// The stages with a recurrence per sample keep their low band at every host rate; stepped
    /// once per host sample (the control) the noise density falls with the rate.
    #[test]
    fn per_sample_stages_keep_their_spectrum_across_host_rates() {
        prepare();
        crate::synth::fw_super2::prepare();
        for st in [
            FwStage::Noise,
            FwStage::MiscPink,
            FwStage::MiscLowpass,
            FwStage::Super24(2),
        ] {
            for hz in [500.0, 6_000.0] {
                let native = low_band_db(&stage(st, 48_000.0, true), 48_000.0, hz);
                for fs in [44_100.0, 96_000.0, 192_000.0] {
                    let db = low_band_db(&stage(st, fs, true), fs, hz);
                    assert!((db - native).abs() < 0.3, "{st:?} {fs} {hz}: {db} {native}");
                }
            }
        }
        let native = low_band_db(&stage(FwStage::Noise, 48_000.0, true), 48_000.0, 500.0);
        let old = low_band_db(&stage(FwStage::Noise, 96_000.0, false), 96_000.0, 500.0);
        assert!(native - old > 2.0, "control: {old} {native}");
    }

    #[test]
    fn a_48_khz_state_renders_the_native_stage_bit_for_bit() {
        for st in [FwStage::Noise, FwStage::MiscPink, FwStage::Sync3] {
            assert_eq!(stage(st, 48_000.0, true), stage(st, 48_000.0, false));
        }
    }
}
