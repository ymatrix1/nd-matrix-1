//! Master Clock tap tempo of the engine (the `MstClkTap` pedal function).
//!
//! Research: `docs/research/master-clock-tap.md`. The panel's own tap key is `ClockUi` in
//! `nord-gui`, with the same rule.

/// ASSUMED: a longer gap between two taps starts a new sequence. The firmware's restart rule was
/// not traced: the booted ARM still averaged a 4 s gap into a running series
/// (`docs/research/master-clock-tap.md`).
const RESET_SEC: f32 = 2.0;
/// Intervals averaged once enough taps are in: the last four.
///
/// VERIFIED (ARM, OS v1.66, `tools/arm_tap_tempo.py`, the five and eleven tap cases).
const WINDOW: usize = 4;
/// Intervals a tempo needs: four taps.
///
/// VERIFIED (ARM, OS v1.66, `tools/arm_tap_tempo.py`): the tempo appears on the fourth tap and is
/// the mean of the three intervals.
const MIN_INTERVALS: usize = 3;
/// Tempo range of a tapped tempo.
///
/// VERIFIED: at most 240 BPM (ARM, `tools/arm_tap_tempo.py`); 30 is the range of
/// `Edt_Com_kMasterClockRate` (`docs/research/arm-edit-params.csv`).
const BPM_RANGE: (f32, f32) = (30.0, 240.0);
/// The pre-firmware limits of [`TapTempo::legacy`]: two taps `0.2..=2.0` s apart, 30..300 BPM.
const LEGACY_MIN_SEC: f32 = 0.2;
const LEGACY_BPM_RANGE: (f32, f32) = (30.0, 300.0);

/// Taps in samples. Fixed size, so a tap never allocates.
#[derive(Debug, Clone)]
pub struct TapTempo {
    /// The pre-firmware rule: the last interval alone, from the second tap.
    pub legacy: bool,
    age: u32,
    intervals: [u32; WINDOW],
    count: usize,
}

impl Default for TapTempo {
    fn default() -> Self {
        Self {
            legacy: false,
            age: u32::MAX,
            intervals: [0; WINDOW],
            count: 0,
        }
    }
}

impl TapTempo {
    /// Advances by one sample (called once per rendered frame).
    pub(super) fn tick(&mut self) {
        self.age = self.age.saturating_add(1);
    }

    /// A tap. Returns the new tempo once the sequence has enough taps.
    pub(super) fn tap(&mut self, sample_rate: f32) -> Option<f32> {
        let age = std::mem::replace(&mut self.age, 0);
        let seconds = age as f32 / sample_rate;
        if self.legacy {
            return (LEGACY_MIN_SEC..=RESET_SEC)
                .contains(&seconds)
                .then(|| (60.0 / seconds).clamp(LEGACY_BPM_RANGE.0, LEGACY_BPM_RANGE.1));
        }
        if age == 0 || seconds > RESET_SEC {
            self.count = 0;
            return None;
        }
        if self.count == WINDOW {
            self.intervals.copy_within(1.., 0);
            self.count -= 1;
        }
        self.intervals[self.count] = age;
        self.count += 1;
        if self.count < MIN_INTERVALS {
            return None;
        }
        let sum: f32 = self.intervals[..self.count].iter().map(|&i| i as f32).sum();
        let mean = sum / self.count as f32 / sample_rate;
        Some((60.0 / mean).clamp(BPM_RANGE.0, BPM_RANGE.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 24_000.0;

    /// Taps after each gap (in samples); the tempo of the last tap.
    fn taps(t: &mut TapTempo, gaps: &[u32]) -> Vec<Option<f32>> {
        gaps.iter()
            .map(|&gap| {
                for _ in 0..gap {
                    t.tick();
                }
                t.tap(RATE)
            })
            .collect()
    }

    fn near(got: Option<f32>, want: f32) -> bool {
        got.is_some_and(|v| (v - want).abs() < 1e-2)
    }

    #[test]
    fn the_fourth_tap_gives_the_mean_of_three_intervals() {
        let got = taps(&mut TapTempo::default(), &[0, 12_000, 12_000, 14_400]);
        assert_eq!(&got[..3], &[None, None, None]);
        assert!(near(got[3], 112.5), "{got:?}");
    }

    #[test]
    fn a_fast_series_stops_at_240_and_a_long_gap_starts_again() {
        let mut t = TapTempo::default();
        assert!(near(taps(&mut t, &[0, 3600, 3600, 3600])[3], 240.0));
        assert_eq!(taps(&mut t, &[60_000, 12_000, 12_000]), [None; 3]);
        assert!(near(taps(&mut t, &[12_000])[0], 120.0));
    }

    #[test]
    fn later_taps_keep_averaging_a_full_window() {
        let mut t = TapTempo::default();
        taps(&mut t, &[0, 24_000, 24_000, 24_000]);
        // the window holds four intervals: 60 BPM leaves it one tap at a time
        let got = taps(&mut t, &[12_000; WINDOW]);
        for (g, want) in got.iter().zip([68.571, 80.0, 96.0, 120.0]) {
            assert!(near(*g, want), "{got:?}");
        }
    }

    #[test]
    fn legacy_takes_the_second_tap_up_to_300() {
        let mut t = TapTempo {
            legacy: true,
            ..TapTempo::default()
        };
        let got = taps(&mut t, &[0, 4800, 2400, 60_000]);
        assert_eq!(got[0], None);
        assert!(near(got[1], 300.0));
        assert_eq!(&got[2..], &[None, None]);
    }
}
