//! Level of the engine key-up sample, capped against the measured output of the note it ends
//! (issue #1721, D1847).
//!
//! The engine key-up is `0.30 * level`, whatever the note has faded to, so a held note swelled
//! back at key-up. Here every note voice keeps the mean square of its own output, and at key-up
//! the release sample's loudest window is held to [`KEY_UP_RATIO`] of that level. The measure
//! takes in everything that fades a note: the recorded decay, the hold and loop decay, stealing
//! and restrikes. The firmware key-up (`--piano-keyup-fw`) is not touched.
//!
//! ASSUMED as a whole: no firmware word or emulated DSP path scales the key-up with the note
//! (`docs/research/piano-keyup-release-swell.md`). Confirmed by a dry recording of one key let
//! go after several hold times.

use super::{LoadedPianoStroke, PianoLayer};

/// Loudest key-up window against the note's level at key-up (-9 dB). ASSUMED: chosen so that the
/// note's own release plus the key-up stays at or under the level held just before, which is what
/// recordings show (about 0 to -4 dB). -6 dB left more programs above it, mostly through effects.
pub(super) const KEY_UP_RATIO: f32 = 0.35;
/// Time constant of the note meter. ASSUMED: longer than a period of the lowest keys' second
/// partial, short against a piano decay.
const METER_TAU_S: f32 = 0.030;
/// Window of the key-up sample's level. ASSUMED: as the release measure of the research note.
const WINDOW_S: f32 = 0.020;
/// Part of the key-up sample searched for its loudest window. ASSUMED, same source.
const SEARCH_S: f32 = 0.140;

/// Running mean square of one voice's output, before the zone gain.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Meter {
    mean_square: f32,
    frames: u32,
}

impl Meter {
    /// Takes one output frame. The first frames are a plain average, so a key let go at once is
    /// not read low.
    #[inline]
    pub(super) fn push(&mut self, left: f32, right: f32, sample_rate: f32) {
        self.frames = self.frames.saturating_add(1);
        let step = (1.0 / self.frames as f32).max(1.0 / (METER_TAU_S * sample_rate));
        let power = 0.5 * (left * left + right * right);
        self.mean_square += step * (power - self.mean_square);
    }
}

/// Mean square of the loudest window near the start of a key-up stroke, at unit voice gain. Reads
/// at most `SEARCH_S` of the sample and allocates nothing.
fn onset_mean_square(stroke: &LoadedPianoStroke, start_frame: f64) -> f32 {
    let start = (start_frame.max(0.0) as usize).min(stroke.pcm.len());
    let end = (start + (SEARCH_S * stroke.sample_rate) as usize).min(stroke.pcm.len());
    let window = ((WINDOW_S * stroke.sample_rate) as usize).max(1);
    let right = stroke.pcm_right.as_deref().unwrap_or(&stroke.pcm);
    let mut loudest = 0.0f32;
    let mut from = start;
    while from < end {
        let to = (from + window).min(end);
        let sum: f32 = (from..to)
            .map(|i| {
                let l = stroke.pcm[i];
                let r = right.get(i).copied().unwrap_or(l);
                0.5 * (l * l + r * r)
            })
            .sum();
        loudest = loudest.max(sum / window as f32);
        from += window / 2 + 1;
    }
    loudest * stroke.gain * stroke.gain
}

impl PianoLayer {
    /// `amp` of the key-up voice of `note`, no louder than [`KEY_UP_RATIO`] of what its released
    /// voices put out. Unchanged while nothing has been rendered for them.
    pub(super) fn capped_key_up_amp(
        &self,
        amp: f32,
        note: u8,
        stroke_idx: usize,
        start_frame: f64,
    ) -> f32 {
        let (mut note_power, mut heard) = (0.0f32, false);
        for v in &self.voices {
            if v.active && v.releasing && !v.is_release_sample && v.note == note {
                note_power += v.meter.mean_square;
                heard |= v.meter.frames > 0;
            }
        }
        let key_power = self
            .sound
            .as_ref()
            .and_then(|s| s.strokes.get(stroke_idx))
            .map_or(0.0, |st| onset_mean_square(st, start_frame));
        if !heard || key_power <= 0.0 {
            return amp;
        }
        amp.min(KEY_UP_RATIO * (note_power / key_power).sqrt())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::piano::NpnoSound;

    #[test]
    fn the_meter_reads_a_steady_tone_from_its_first_frame() {
        let mut m = Meter::default();
        m.push(0.5, 0.5, 48_000.0);
        assert!((m.mean_square - 0.25).abs() < 1e-6);
        for _ in 0..48_000 {
            m.push(0.1, 0.1, 48_000.0);
        }
        assert!((m.mean_square - 0.01).abs() < 1e-4, "{}", m.mean_square);
    }

    #[test]
    fn the_onset_level_is_the_loudest_window_with_the_stroke_gain() {
        let mut pcm = vec![0.0f32; 48_000];
        pcm[2_000..4_000].fill(0.5);
        pcm[20_000..30_000].fill(1.0); // after the searched part
        let mut sound = NpnoSound::new_synthetic("s", 60, &pcm, 48_000.0);
        sound.strokes[0].gain = 2.0;
        let got = onset_mean_square(&sound.strokes[0], 0.0);
        assert!((got - 1.0).abs() < 0.01, "{got}");
        assert_eq!(onset_mean_square(&sound.strokes[0], 1e9), 0.0);
    }
}
