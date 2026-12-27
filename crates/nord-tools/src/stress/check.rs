//! Checks on takes: output health, sustain after release, block size and host rate dependence.

use super::render::{marks, Take};
use super::script::{RELEASE_S, TOTAL_S};
use crate::parity_metrics::{BANDS_HZ, BAND_FLOOR_DB};
use serde::Serialize;

fn db(x: f64) -> f64 {
    20.0 * x.max(1e-10).log10()
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

fn mono(t: &Take) -> Vec<f32> {
    t.left
        .iter()
        .zip(&t.right)
        .map(|(l, r)| 0.5 * (l + r))
        .collect()
}

/// Output health of one take.
#[derive(Debug, Clone, Serialize)]
pub struct Health {
    pub non_finite: usize,
    pub peak_db: f64,
    /// Samples at full scale.
    pub full_scale: usize,
    /// Share of frames the limiter had to act on.
    pub limited_share: f64,
    /// Largest sample to sample step, a click indicator.
    pub max_step: f64,
    /// Level of the last second, and of the second before it.
    pub tail_db: f64,
    pub tail_prev_db: f64,
    /// Largest step in the 5 ms from the program change, and in the 100 ms before it.
    pub change_step: f64,
    pub before_step: f64,
}

/// Largest sample to sample step of either channel in `from..to`.
fn max_step(t: &Take, from: usize, to: usize) -> f32 {
    [&t.left, &t.right]
        .iter()
        .filter_map(|c| c.get(from.min(c.len())..to.min(c.len())))
        .flat_map(|c| c.windows(2).map(|w| (w[1] - w[0]).abs()))
        .filter(|v| v.is_finite())
        .fold(0.0f32, f32::max)
}

/// Measures `t`, rendered at `rate` Hz.
pub fn health(t: &Take, rate: f32) -> Health {
    let all = || t.left.iter().chain(&t.right);
    let change = marks(rate).0;
    let ms = |x: f32| (x * rate / 1000.0) as usize;
    let step = max_step(t, 0, t.left.len());
    let m = mono(t);
    let sec = rate as usize;
    let end = m.len();
    Health {
        non_finite: all().filter(|v| !v.is_finite()).count(),
        peak_db: db(f64::from(
            all()
                .filter(|v| v.is_finite())
                .fold(0.0f32, |p, v| p.max(v.abs())),
        )),
        full_scale: all().filter(|v| v.abs() >= 0.99999).count(),
        limited_share: t.clamped_frames as f64 / t.left.len().max(1) as f64,
        max_step: f64::from(step),
        change_step: f64::from(max_step(t, change.saturating_sub(1), change + ms(5.0))),
        before_step: f64::from(max_step(t, change.saturating_sub(ms(100.0)), change)),
        tail_db: db(rms(&m[end.saturating_sub(sec)..])),
        tail_prev_db: db(rms(&m[end.saturating_sub(2 * sec)..end.saturating_sub(sec)])),
    }
}

/// True when the output neither died away nor keeps dying away after every key and pedal was up.
/// ASSUMED: audible above -60 dBFS, "not dying" is less than 1 dB lower than a second before.
pub fn sustains(h: &Health) -> bool {
    h.tail_db > -60.0 && h.tail_db > h.tail_prev_db - 1.0
}

/// Difference of two takes of the same run that only differ in block sizes.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlockDiff {
    pub first_frame: Option<usize>,
    pub samples: usize,
    /// Peak of the difference in dBFS.
    pub peak_db: f64,
    /// RMS of the difference relative to the RMS of the reference, in dB.
    pub rel_db: f64,
}

/// `None` when the two takes are bit identical.
pub fn block_diff(reference: &Take, other: &Take) -> Option<BlockDiff> {
    let pairs = [
        (&reference.left, &other.left),
        (&reference.right, &other.right),
    ];
    let (mut first, mut samples, mut peak, mut err, mut sig) = (None, 0, 0.0f64, 0.0, 0.0);
    for (a, b) in pairs {
        for (i, (x, y)) in a.iter().zip(b).enumerate() {
            sig += f64::from(*x).powi(2);
            if x.to_bits() != y.to_bits() {
                first = Some(first.map_or(i, |f: usize| f.min(i)));
                samples += 1;
                let d = f64::from(x - y);
                peak = peak.max(d.abs());
                err += d * d;
            }
        }
    }
    (samples > 0).then(|| BlockDiff {
        first_frame: first,
        samples,
        peak_db: db(peak),
        rel_db: 10.0 * (err / f64::max(sig, 1e-20)).max(1e-20).log10(),
    })
}

/// Difference between the same run at two host rates.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RateDiff {
    /// Largest absolute level difference over one second windows that are audible at either rate.
    pub level_db: f64,
    /// Second of that window.
    pub level_at_s: usize,
    /// Largest absolute difference of the band shares of a window (bands above -30 dB only).
    pub band_db: f64,
    pub band: usize,
    /// Level of that band in that window in dBFS (the louder of the two rates): how audible it is.
    pub band_dbfs: f64,
}

/// Compares `var` (at `var_rate`) with `base` (at `base_rate`) one second at a time.
pub fn rate_diff(base: &Take, base_rate: f32, var: &Take, var_rate: f32) -> RateDiff {
    let (a, b) = (mono(base), mono(var));
    let mut out = RateDiff {
        level_db: 0.0,
        level_at_s: 0,
        band_db: 0.0,
        band: 0,
        band_dbfs: -200.0,
    };
    for s in 0..TOTAL_S as usize {
        let win = |x: &[f32], r: f32| {
            let n = r as usize;
            x.get(s * n..(s + 1) * n).map(<[f32]>::to_vec)
        };
        let (Some(x), Some(y)) = (win(&a, base_rate), win(&b, var_rate)) else {
            break;
        };
        let (lx, ly) = (db(rms(&x)), db(rms(&y)));
        if lx.max(ly) < -55.0 {
            continue;
        }
        if (ly - lx).abs() > out.level_db {
            (out.level_db, out.level_at_s) = ((ly - lx).abs(), s);
        }
        let (bx, by) = (bands(&x, base_rate), bands(&y, var_rate));
        for i in 0..6 {
            if bx[i].max(by[i]) > -30.0 && (by[i] - bx[i]).abs() > out.band_db {
                (out.band_db, out.band) = ((by[i] - bx[i]).abs(), i);
                out.band_dbfs = (lx + bx[i]).max(ly + by[i]);
            }
        }
    }
    out
}

/// Band shares in dB of the total below 20 kHz (the bands of `parity_metrics`).
fn bands(x: &[f32], rate: f32) -> [f64; 6] {
    let p = crate::band_response::power_spectrum_padded(x);
    let bin = f64::from(rate) / (2 * p.len()) as f64;
    let mut sum = [0.0f64; 6];
    for (k, pw) in p.iter().enumerate() {
        let f = k as f64 * bin;
        if f >= BANDS_HZ[0] {
            if let Some(b) = (0..6).find(|&b| f < BANDS_HZ[b + 1]) {
                sum[b] += pw;
            }
        }
    }
    let total: f64 = sum.iter().sum();
    sum.map(|v| {
        if v > 0.0 {
            (10.0 * (v / total).log10()).max(BAND_FLOOR_DB)
        } else {
            BAND_FLOOR_DB
        }
    })
}

/// The script leaves a tail to look at.
const _: () = assert!(TOTAL_S - RELEASE_S >= 3.0);

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: f32, amp: f32, hz: f32) -> Take {
        let x: Vec<f32> = (0..(TOTAL_S as f32 * rate) as usize)
            .map(|i| amp * (std::f32::consts::TAU * hz * i as f32 / rate).sin())
            .collect();
        Take {
            left: x.clone(),
            right: x,
            ..Take::default()
        }
    }

    #[test]
    fn a_steady_tone_sustains_and_silence_does_not() {
        let h = health(&tone(8_000.0, 0.5, 440.0), 8_000.0);
        assert!(sustains(&h), "{h:?}");
        assert!((h.peak_db + 6.02).abs() < 0.1 && h.non_finite == 0);
        assert!(!sustains(&health(&tone(8_000.0, 0.0, 440.0), 8_000.0)));
    }

    #[test]
    fn block_diff_finds_the_first_changed_sample() {
        let a = tone(8_000.0, 0.5, 440.0);
        assert_eq!(block_diff(&a, &a.clone()), None);
        let mut b = a.clone();
        b.right[100] += 0.25;
        let d = block_diff(&a, &b).unwrap();
        assert_eq!((d.first_frame, d.samples), (Some(100), 1));
        assert!((d.peak_db + 12.04).abs() < 0.1);
    }

    #[test]
    fn a_step_at_the_program_change_is_seen() {
        let mut t = tone(8_000.0, 0.1, 100.0);
        let clean = health(&t, 8_000.0);
        let change = marks(8_000.0).0;
        t.left[change] += 0.9;
        let clicked = health(&t, 8_000.0);
        assert!(clicked.change_step > 0.8 && clicked.before_step < 0.02);
        assert!(clean.change_step < 0.02);
    }

    #[test]
    fn rate_diff_sees_level_and_band_changes_only() {
        let a = tone(48_000.0, 0.5, 1_000.0);
        let same = rate_diff(&a, 48_000.0, &tone(44_100.0, 0.5, 1_000.0), 44_100.0);
        assert!(same.level_db < 0.1 && same.band_db < 0.5, "{same:?}");
        let quiet = rate_diff(&a, 48_000.0, &tone(96_000.0, 0.25, 1_000.0), 96_000.0);
        assert!((quiet.level_db - 6.02).abs() < 0.1, "{quiet:?}");
        let moved = rate_diff(&a, 48_000.0, &tone(96_000.0, 0.5, 5_000.0), 96_000.0);
        assert!(moved.band_db > 20.0, "{moved:?}");
        assert!((moved.band_dbfs + 9.0).abs() < 0.2, "{moved:?}");
    }
}
