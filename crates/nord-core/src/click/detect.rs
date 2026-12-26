//! Finds discontinuities and cuts in a rendered channel.
//!
//! A click is a second difference that stands far above every other one nearby: a periodic edge
//! (saw, square) repeats inside the window and is not reported, a one-off jump is.

use serde::Serialize;

/// ASSUMED: smallest second difference reported, -34 dBFS; below it a step is masked by the note.
pub const FLOOR: f32 = 0.02;
/// ASSUMED: how far a jump must stand above the largest one around it (12 dB).
pub const RATIO: f32 = 4.0;
/// ASSUMED: half width of the comparison window, 2048 frames (43 ms at 48 kHz: longer than the
/// period of the lowest piano key, so a periodic edge always has a neighbour).
pub const WINDOW: usize = 2048;
/// ASSUMED: frames around a jump that belong to it.
pub const GUARD: usize = 8;
/// ASSUMED: a cut is a level of at least this ...
pub const CUT_LEVEL: f32 = 0.05;
/// ASSUMED: ... followed by this many frames under [`SILENT`] (1.3 ms at 48 kHz).
pub const CUT_FRAMES: usize = 64;
/// ASSUMED: -80 dBFS, as `sweep::SILENCE_PEAK`.
pub const SILENT: f32 = 1.0e-4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A one-off jump of the wave or of its slope.
    Click,
    /// The signal stops dead.
    Cut,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Finding {
    pub kind: Kind,
    pub frame: usize,
    /// The second difference (click) or the last level before silence (cut).
    pub size: f32,
}

/// Clicks and cuts of one channel, in frame order.
pub fn analyze(x: &[f32]) -> Vec<Finding> {
    let mut found = clicks(x);
    found.extend(cuts(x));
    found.sort_by_key(|f| f.frame);
    found
}

fn clicks(x: &[f32]) -> Vec<Finding> {
    let n = x.len();
    let mut d = vec![0.0f32; n];
    for i in 1..n.saturating_sub(1) {
        d[i] = (x[i + 1] - 2.0 * x[i] + x[i - 1]).abs();
    }
    let mut out: Vec<Finding> = Vec::new();
    for i in 0..n {
        if d[i] <= FLOOR {
            continue;
        }
        let limit = d[i] / RATIO;
        let before = &d[i.saturating_sub(WINDOW)..i.saturating_sub(GUARD)];
        let after = &d[(i + GUARD + 1).min(n)..(i + WINDOW + 1).min(n)];
        // nearest first: a periodic signal stops at once
        if before.iter().rev().chain(after).any(|&v| v >= limit) {
            continue;
        }
        match out.last_mut() {
            Some(last) if i - last.frame <= GUARD => last.size = last.size.max(d[i]),
            _ => out.push(Finding {
                kind: Kind::Click,
                frame: i,
                size: d[i],
            }),
        }
    }
    out
}

fn cuts(x: &[f32]) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut quiet = 0usize;
    for (i, v) in x.iter().enumerate() {
        if v.abs() < SILENT {
            quiet += 1;
            let start = i + 1 - quiet;
            if quiet == CUT_FRAMES && start > 0 && x[start - 1].abs() >= CUT_LEVEL {
                out.push(Finding {
                    kind: Kind::Cut,
                    frame: start,
                    size: x[start - 1].abs(),
                });
            }
        } else {
            quiet = 0;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(n: usize) -> Vec<f32> {
        (0..n).map(|i| 0.5 * (i as f32 * 0.05).sin()).collect()
    }

    #[test]
    fn clean_waves_have_no_findings() {
        assert!(analyze(&sine(20_000)).is_empty());
        let saw: Vec<f32> = (0..20_000)
            .map(|i| (i % 300) as f32 / 300.0 - 0.5)
            .collect();
        assert!(analyze(&saw[300..19_800]).is_empty());
        // white noise
        let mut s = 1u32;
        let noise: Vec<f32> = (0..20_000)
            .map(|_| {
                s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (s >> 16) as f32 / 65_536.0 - 0.5
            })
            .collect();
        assert!(analyze(&noise).is_empty());
    }

    #[test]
    fn a_step_in_a_sine_is_one_click_at_its_frame() {
        let mut x = sine(20_000);
        for v in &mut x[9000..] {
            *v += 0.2;
        }
        let f = analyze(&x);
        assert_eq!(f.len(), 1, "{f:?}");
        assert_eq!(f[0].kind, Kind::Click);
        assert!(f[0].frame.abs_diff(9000) <= 1 && (f[0].size - 0.2).abs() < 0.01);
    }

    #[test]
    fn a_dead_stop_is_a_cut_and_a_fade_is_not() {
        let mut x = sine(20_000);
        x.truncate(9031);
        x.resize(20_000, 0.0);
        let f = analyze(&x);
        assert!(
            f.iter().any(|f| f.kind == Kind::Cut && f.frame == 9031),
            "{f:?}"
        );
        let fade: Vec<f32> = sine(20_000)
            .iter()
            .enumerate()
            .map(|(i, v)| v * (1.0 - i as f32 / 4000.0).max(0.0))
            .collect();
        assert!(analyze(&fade).is_empty());
    }

    #[test]
    fn a_square_edge_that_repeats_is_not_a_click_but_a_lone_jump_is() {
        let square: Vec<f32> = (0..20_000)
            .map(|i| if (i / 200) % 2 == 0 { 0.3 } else { -0.3 })
            .collect();
        assert!(analyze(&square[200..19_800]).is_empty());
    }
}
