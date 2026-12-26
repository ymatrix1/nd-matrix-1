//! The program reverb of the LLE against the ports `FwReverb` (Spring, types 0 and 1) and
//! `FwReverbMulti` (types 2..11) on the same dry signal.
//!
//! The LLE runs one program twice, with `kRvbAmt` 0 (the reverb passes its input through) and with
//! the amount under test. The port is fed the amount 0 render. Both wet parts are what is left
//! after `reverb_dry(amount) * dry` is taken out, so dry path differences cancel
//! (`docs/research/reverb-lle-vs-port.md`). Levels and decay only: nothing here reads firmware
//! bytes, the WAVs are local files.

use nord_core::fx::fw_map::{reverb_dry, reverb_send};
use nord_core::fx::{FwReverb, FwReverbMulti};

/// Planar stereo signal.
pub type Stereo = [Vec<f32>; 2];

/// The port's output for `dry` at `kRvbType` `rvb_type` and UI amount `ui` (0..=127), one call
/// per frame at the rate of `dry` (no rate conversion: the LLE renders at the DSP frame rate).
/// `ring_words` selects the firmware's list pointer words of a multi-tap type (the engine default);
/// the Spring types have no such words.
pub fn port_render(dry: &Stereo, rvb_type: usize, ui: f32, ring_words: bool) -> Option<Stereo> {
    if rvb_type < 2 {
        let mut rv = FwReverb::new(rvb_type);
        rv.set_amount(ui, true);
        return Some(render(dry, |x| rv.process_frame(x)));
    }
    let mut rv = FwReverbMulti::new(rvb_type)?;
    rv.set_ring_words(ring_words);
    rv.set_amount(ui, true);
    Some(render(dry, |x| rv.process_frame(x)))
}

fn render(dry: &Stereo, mut frame: impl FnMut([f32; 2]) -> [f32; 2]) -> Stereo {
    let n = dry[0].len().min(dry[1].len());
    let mut out: Stereo = [Vec::with_capacity(n), Vec::with_capacity(n)];
    for (&l, &r) in dry[0].iter().zip(&dry[1]) {
        let y = frame([l, r]);
        out[0].push(y[0]);
        out[1].push(y[1]);
    }
    out
}

/// Frames by which the port's output lags its input (`port_render`, both dry and wet).
pub const PORT_LATENCY: usize = 4;

/// `full` without its dry part: `full - reverb_dry(ui) * dry`, `dry` delayed by `lag` frames
/// ([`PORT_LATENCY`] for the port, 0 for two renders of the same chain).
pub fn wet_part(full: &Stereo, dry: &Stereo, ui: f32, lag: usize) -> Stereo {
    let g = reverb_dry(ui);
    let ch = |c: usize| {
        full[c]
            .iter()
            .enumerate()
            .take(dry[c].len())
            .map(|(n, f)| f - n.checked_sub(lag).map_or(0.0, |k| g * dry[c][k]))
            .collect()
    };
    [ch(0), ch(1)]
}

/// How far `port` is from `lle` sample by sample: the energy of `lle - port` over the energy of
/// `lle` in dB, at the delay of `port` in `-max_lag..=max_lag` that makes it smallest, and that
/// delay. No gain is fitted. `None` when `lle` is silent.
pub fn residual_db(lle: &Stereo, port: &Stereo, max_lag: isize) -> Option<(f64, isize)> {
    let n = lle[0].len().min(port[0].len()) as isize;
    let energy: f64 = lle
        .iter()
        .flat_map(|c| &c[..n as usize])
        .map(|&v| f64::from(v) * f64::from(v))
        .sum();
    (-max_lag..=max_lag)
        .map(|lag| {
            let diff: f64 = (0..2)
                .flat_map(|c| (0..n).map(move |i| (c, i)))
                .map(|(c, i)| {
                    let p = usize::try_from(i - lag).ok().and_then(|k| port[c].get(k));
                    f64::from(lle[c][i as usize] - p.copied().unwrap_or(0.0)).powi(2)
                })
                .sum();
            (10.0 * (diff / energy).log10(), lag)
        })
        .filter(|_| energy > 0.0)
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// RMS of both channels over `from_s..to_s`, in dB re full scale; `None` for an empty or silent
/// window.
pub fn level_db(x: &Stereo, rate: f64, from_s: f64, to_s: f64) -> Option<f64> {
    let n = x[0].len().min(x[1].len());
    let a = ((from_s * rate) as usize).min(n);
    let b = ((to_s * rate) as usize).min(n);
    let sum: f64 = x
        .iter()
        .flat_map(|c| &c[a..b.max(a)])
        .map(|&v| f64::from(v) * f64::from(v))
        .sum();
    (b > a && sum > 0.0).then(|| 10.0 * (sum / (2.0 * (b - a) as f64)).log10())
}

/// Decay time for 60 dB from a least squares line through the window levels of `from_s..to_s`
/// (windows of `win_s`). `None` with under three windows or a level that does not fall.
pub fn decay_t60(x: &Stereo, rate: f64, from_s: f64, to_s: f64, win_s: f64) -> Option<f64> {
    let count = ((to_s - from_s) / win_s).floor() as usize;
    let points: Vec<(f64, f64)> = (0..count)
        .filter_map(|i| {
            let t = from_s + i as f64 * win_s;
            level_db(x, rate, t, t + win_s).map(|db| (t, db))
        })
        .collect();
    if points.len() < 3 {
        return None;
    }
    let n = points.len() as f64;
    let (mt, md) = points
        .iter()
        .fold((0.0, 0.0), |(a, b), &(t, d)| (a + t / n, b + d / n));
    let num: f64 = points.iter().map(|&(t, d)| (t - mt) * (d - md)).sum();
    let den: f64 = points.iter().map(|&(t, _)| (t - mt) * (t - mt)).sum();
    let slope = num / den;
    (slope < 0.0).then_some(-60.0 / slope)
}

/// The send word of `ui`, for the report.
pub fn send_word(ui: f32) -> f32 {
    reverb_send(ui)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn burst(n: usize) -> Stereo {
        let mono: Vec<f32> = (0..n)
            .map(|i| {
                if i < 2000 {
                    ((i % 97) as f32 / 97.0 - 0.5) * 0.2
                } else {
                    0.0
                }
            })
            .collect();
        [mono.clone(), mono]
    }

    /// Frames of silence in front of a burst: the port's dry gain glides from 0 (pole 0.9913 per
    /// call of 4 frames), so it needs this long to reach its word.
    const LEAD: usize = 40_000;

    fn late_burst(n: usize) -> Stereo {
        burst(n).map(|c| [vec![0.0; LEAD], c].concat())
    }

    /// Largest difference between the port's output and `gain` times `dry`, latency taken out.
    fn dry_error(out: &Stereo, dry: &Stereo, gain: f32) -> f32 {
        (LEAD..dry[0].len() - PORT_LATENCY)
            .map(|n| (out[0][n + PORT_LATENCY] - gain * dry[0][n]).abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn amount_zero_returns_the_dry_signal_late_by_the_block() {
        let dry = late_burst(2048);
        let out = port_render(&dry, 8, 0.0, false).unwrap();
        assert!(dry_error(&out, &dry, 1.0) < 1e-4);
        assert!(port_render(&dry, 12, 0.0, false).is_none());
        for spring in [0, 1] {
            let out = port_render(&dry, spring, 0.0, false).unwrap();
            assert!(dry_error(&out, &dry, 1.0) < 1e-4, "type {spring}");
        }
    }

    #[test]
    fn wet_part_takes_out_the_dry_word_at_the_given_lag() {
        let dry = late_burst(2048);
        let g = reverb_dry(38.0);
        let full = [
            dry[0].iter().map(|v| g * v).collect(),
            dry[1].iter().map(|v| g * v).collect(),
        ];
        let wet = wet_part(&full, &dry, 38.0, 0);
        assert_eq!(level_db(&wet, 48_000.0, 0.0, 1.0), None);
        // The port returns the dry word `PORT_LATENCY` frames late; the reverb itself is still
        // silent this soon after the onset.
        let out = port_render(&dry, 8, 38.0, false).unwrap();
        let onset = |w: &Stereo| {
            let from = LEAD as f64 / 48_000.0;
            level_db(w, 48_000.0, from, from + 100.0 / 48_000.0)
        };
        let aligned = onset(&wet_part(&out, &dry, 38.0, PORT_LATENCY));
        let unaligned = onset(&wet_part(&out, &dry, 38.0, 0));
        assert!(aligned.unwrap_or(-200.0) < -90.0, "{aligned:?}");
        assert!(unaligned.unwrap() > -60.0, "{unaligned:?}");
        assert!(send_word(38.0) > 0.0 && send_word(0.0) == 0.0);
    }

    #[test]
    fn residual_finds_the_delay_and_sees_a_level_error() {
        let x = burst(4096);
        let late: Stereo = x.clone().map(|c| [vec![0.0; 3], c].concat());
        let (db, lag) = residual_db(&late, &x, 8).unwrap();
        assert!(db < -200.0 && lag == 3, "{db} {lag}");
        let half: Stereo = x.clone().map(|c| c.iter().map(|v| 0.5 * v).collect());
        let (db, lag) = residual_db(&x, &half, 8).unwrap();
        assert!((db + 6.02).abs() < 0.01 && lag == 0, "{db} {lag}");
        let silent: Stereo = [vec![0.0; 64], vec![0.0; 64]];
        assert_eq!(residual_db(&silent, &x, 2), None);
    }

    #[test]
    fn ring_words_change_the_render() {
        let dry = late_burst(20_000);
        let plain = port_render(&dry, 8, 127.0, false).unwrap();
        let ring = port_render(&dry, 8, 127.0, true).unwrap();
        assert!(residual_db(&plain, &ring, 0).unwrap().0 > -20.0);
    }

    #[test]
    fn decay_of_a_known_exponential_is_recovered() {
        let rate = 8_000.0;
        // 60 dB in 2 s
        let x: Vec<f32> = (0..16_000)
            .map(|i| 10f64.powf(-3.0 * (i as f64 / rate) / 2.0) as f32)
            .collect();
        let s = [x.clone(), x];
        let t60 = decay_t60(&s, rate, 0.0, 2.0, 0.1).unwrap();
        assert!((t60 - 2.0).abs() < 0.01, "{t60}");
        assert_eq!(decay_t60(&s, rate, 0.0, 0.2, 0.1), None);
    }
}
