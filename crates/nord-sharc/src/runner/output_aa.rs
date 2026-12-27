//! Opt-in anti-alias filter for the 2:1 step of the FX output (`NS4_LLE_OUTPUT_AA=1`).
//!
//! The FX core's 4 output frames of a pass are at twice the frame rate and the host runs at the
//! frame rate. [`super::audio_bus_node::halve_output`] drops every second frame unfiltered, so
//! everything above `F / 2` folds into the audio band (`docs/research/lle-output-alias.md`). The
//! hardware sends the DAC all 4 frames, so a recording at about the frame rate holds only what is
//! below `F / 2`; this filter removes the rest before the step.
//!
//! * ASSUMED: the filter itself. It stands for the band limit of a capture, it is not a firmware
//!   or DAC filter. A 95 tap windowed sinc (Blackman window), cutoff a quarter of the input rate:
//!   flat within 0.01 dB up to 0.21 and at least 70 dB down from 0.29 of the input rate
//!   (`the_filter_passes_the_audio_band_and_stops_what_would_fold`).

use super::audio_bus::Frame;

/// Environment switch: `1`, `true` or `on` turns the filter on, firmware FX pass rate only.
pub const OUTPUT_AA_ENV: &str = "NS4_LLE_OUTPUT_AA";

/// ASSUMED: filter length, the shortest tried that meets the bounds in the module doc.
pub const TAPS: usize = 95;

/// Whether a value of [`OUTPUT_AA_ENV`] asks for the filter.
pub fn requested(value: Option<&str>) -> bool {
    matches!(
        value.map(str::trim).map(str::to_ascii_lowercase).as_deref(),
        Some("1" | "true" | "on")
    )
}

/// Low pass and 2:1 decimator of a stereo stream. All state is inside; no allocation per pass.
#[derive(Clone, Debug)]
pub struct HalfBand {
    taps: [f32; TAPS],
    history: [Frame; TAPS],
    newest: usize,
}

impl Default for HalfBand {
    fn default() -> Self {
        Self::new()
    }
}

impl HalfBand {
    pub fn new() -> Self {
        let mid = (TAPS - 1) as f64 / 2.0;
        let mut taps = [0.0f64; TAPS];
        for (k, tap) in taps.iter_mut().enumerate() {
            let t = k as f64 - mid;
            let sinc = if t == 0.0 {
                0.5
            } else {
                (std::f64::consts::FRAC_PI_2 * t).sin() / (std::f64::consts::PI * t)
            };
            let w = std::f64::consts::TAU * (k as f64 + 1.0) / (TAPS as f64 + 1.0);
            *tap = sinc * (0.42 - 0.5 * w.cos() + 0.08 * (2.0 * w).cos());
        }
        let gain: f64 = taps.iter().sum();
        Self {
            taps: taps.map(|t| (t / gain) as f32),
            history: [[0.0; 2]; TAPS],
            newest: 0,
        }
    }

    /// Filters `out` and keeps the frames [`halve_output`](super::audio_bus_node::halve_output)
    /// keeps: every second one, from the first.
    pub fn halve(&mut self, out: &mut Vec<Frame>) {
        for i in 0..out.len() {
            self.newest = (self.newest + 1) % TAPS;
            self.history[self.newest] = out[i];
            if i % 2 == 0 {
                out[i / 2] = self.filtered();
            }
        }
        out.truncate(out.len().div_ceil(2));
    }

    fn filtered(&self) -> Frame {
        let mut sum = [0.0f32; 2];
        let mut at = self.newest;
        for tap in &self.taps {
            sum[0] += tap * self.history[at][0];
            sum[1] += tap * self.history[at][1];
            at = if at == 0 { TAPS - 1 } else { at - 1 };
        }
        sum
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gain in dB of a tone at `cycles` per input frame, read from the decimated output in
    /// passes of 4 frames.
    fn gain_db(cycles: f64) -> f64 {
        let mut f = HalfBand::new();
        let (mut power, mut n) = (0.0f64, 0u32);
        for pass in 0..4000u32 {
            let mut out: Vec<Frame> = (0..4)
                .map(|k| {
                    let x = (std::f64::consts::TAU * cycles * f64::from(4 * pass + k)).cos();
                    [x as f32, -x as f32]
                })
                .collect();
            f.halve(&mut out);
            assert_eq!(out.len(), 2);
            if pass >= 100 {
                for s in out {
                    assert_eq!(s[0], -s[1], "the channels are filtered alike");
                    power += f64::from(s[0]).powi(2);
                    n += 1;
                }
            }
        }
        10.0 * (power / f64::from(n) / 0.5).log10()
    }

    #[test]
    fn the_filter_passes_the_audio_band_and_stops_what_would_fold() {
        for cycles in [0.001, 0.05, 0.11, 0.17, 0.21] {
            let g = gain_db(cycles);
            assert!(g.abs() < 0.01, "{cycles}: {g}");
        }
        for cycles in [0.29, 0.33, 0.41, 0.47] {
            let g = gain_db(cycles);
            assert!(g < -70.0, "{cycles}: {g}");
        }
    }

    #[test]
    fn a_constant_keeps_its_level_and_an_empty_pass_stays_empty() {
        let mut f = HalfBand::default();
        let mut out = Vec::new();
        f.halve(&mut out);
        assert!(out.is_empty());
        for _ in 0..TAPS {
            out = vec![[0.5, 0.25]; 4];
            f.halve(&mut out);
        }
        assert!((out[1][0] - 0.5).abs() < 1e-6 && (out[1][1] - 0.25).abs() < 1e-6);
    }

    #[test]
    fn the_switch_is_off_unless_asked() {
        assert!(requested(Some("1")) && requested(Some(" On ")) && requested(Some("true")));
        assert!(!requested(None) && !requested(Some("")) && !requested(Some("0")));
    }
}
