//! The tempo estimator of the firmware's external MIDI clock handler (OS v1.66 `0xC023D914`),
//! opt-in.
//!
//! VERIFIED (ARM run, `tools/arm_master_clock.py`, `docs/research/master-clock-fw.md`): the accepted
//! interval, the 0.96 / 0.04 average, the median of three for an outlier and the snap after eight
//! steady clocks. Not ported: the position servo that follows the clock's phase, the handling of a
//! stale timestamp and the hold-off the handler has before it starts to average.

/// Ticks per second of the timer the handler reads. VERIFIED: `docs/research/arm-tick-timers.md`.
/// Checked by `tests::the_interval_range_and_tick_rate_are_the_arm_ones`.
const TICK_HZ: u64 = 24_000;
/// Shortest and longest accepted interval in ticks. VERIFIED: the handler's range test.
/// Checked by `tests::the_interval_range_and_tick_rate_are_the_arm_ones`.
const MIN_TICKS: u64 = 151;
const MAX_TICKS: u64 = 2499;
/// Weight of the new interval and of the old average. VERIFIED: the handler object after boot.
/// Checked by `tests::the_average_follows_the_arm_run`,
/// `tests::eight_steady_clocks_snap_the_average`.
const NEW: f64 = 0.04;
const OLD: f64 = 0.96;
/// State after boot: the average (120 BPM) and the three kept intervals. VERIFIED (same object).
/// Checked by `tests::the_average_follows_the_arm_run`,
/// `tests::eight_steady_clocks_snap_the_average`.
const BOOT_AVERAGE: f64 = 500.0;
const BOOT_RING: [u32; 3] = [0, 150, 2500];
/// Consecutive steady clocks before the average may jump. VERIFIED (handler).
/// Checked by `tests::the_average_follows_the_arm_run`,
/// `tests::eight_steady_clocks_snap_the_average`.
const SNAP_AFTER: u32 = 8;

/// Beats per minute of an interval of one tick: `TICK_HZ * 60 / 24` clocks.
const BPM_TICKS: f64 = 60_000.0;

/// Lowest tempo the estimator can give (the longest accepted interval).
pub const CLOCK_BPM_MIN: f32 = (BPM_TICKS / MAX_TICKS as f64) as f32;
/// Highest tempo the estimator can give (the shortest accepted interval).
pub const CLOCK_BPM_MAX: f32 = (BPM_TICKS / MIN_TICKS as f64) as f32;

/// Estimator state; the firmware keeps it across a stopped clock.
#[derive(Debug, Clone)]
pub(super) struct FwTempo {
    /// Timestamp of the last clock in ticks.
    last: Option<u64>,
    average: f64,
    ring: [u32; 3],
    at: usize,
    /// Open interval around the previous accepted one (0.9 to 1.1 times it).
    window: (u32, u32),
    steady: u32,
    first: u32,
}

impl Default for FwTempo {
    fn default() -> Self {
        Self {
            last: None,
            average: BOOT_AVERAGE,
            ring: BOOT_RING,
            at: 0,
            window: (0, 0),
            steady: 0,
            first: 0,
        }
    }
}

impl FwTempo {
    /// One Timing Clock at `time_us`; the tempo in BPM if the interval is accepted.
    pub(super) fn tick(&mut self, time_us: u64) -> Option<f32> {
        let now = (u128::from(time_us) * u128::from(TICK_HZ) / 1_000_000) as u64;
        let last = self.last.replace(now)?;
        let ticks = now.wrapping_sub(last);
        if !(MIN_TICKS..=MAX_TICKS).contains(&ticks) {
            return None;
        }
        Some(self.interval(ticks as u32))
    }

    fn interval(&mut self, ticks: u32) -> f32 {
        self.ring[self.at] = ticks;
        self.at = (self.at + 1) % self.ring.len();
        let new = f64::from(ticks);
        let outlier = new > self.average * 1.1 || new < self.average * 0.91;
        let used = if outlier {
            let mut sorted = self.ring;
            sorted.sort_unstable();
            f64::from(sorted[1])
        } else {
            new
        };
        self.average = used * NEW + self.average * OLD;
        let (low, high) = self.window;
        if ticks > low && ticks < high && self.steady < SNAP_AFTER {
            if self.steady == 0 {
                self.first = ticks;
            }
            self.steady += 1;
            if self.steady == SNAP_AFTER {
                let first = f64::from(self.first);
                if (first * 0.95).trunc() > self.average || (first * 1.05).trunc() < self.average {
                    self.average = first;
                }
            }
        } else {
            self.steady = 0;
        }
        self.window = ((new * 0.9) as u32, (new * 1.1) as u32);
        (BPM_TICKS / self.average) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The averages the booted ARM held after each of these intervals
    /// (`tools/arm_master_clock.py`).
    #[test]
    fn the_average_follows_the_arm_run() {
        let mut law = FwTempo::default();
        let mut average = |ticks| {
            law.interval(ticks);
            law.average
        };
        for _ in 0..12 {
            assert_eq!(average(500), 500.0);
        }
        // the first long interval is an outlier and the median of three drops it
        for want in [500.0, 504.0, 507.84, 511.5264, 515.0653, 518.4627] {
            assert!((average(600) - want).abs() < 1e-3, "{want}");
        }
        for want in [521.7242, 520.8553, 520.021] {
            let got = average(if want > 521.0 { 1000 } else { 500 });
            assert!((got - want).abs() < 1e-3, "{got} {want}");
        }
    }

    #[test]
    fn eight_steady_clocks_snap_the_average() {
        let mut law = FwTempo::default();
        let out: Vec<f32> = (0..10).map(|_| law.interval(1000)).collect();
        assert!(out[7] < 100.0 && out[7] > 60.0, "{out:?}");
        assert_eq!(out[8], 60.0, "{out:?}");
    }

    /// The range test of the handler, run at its two edges on the booted ARM
    /// (`tools/arm_master_clock.py` objects): from the boot state one interval of 150 or 2500
    /// ticks leaves the average at 500, 151 gives 486.04 and 2499 gives 579.96.
    #[test]
    fn the_interval_range_and_tick_rate_are_the_arm_ones() {
        let after = |micros: u64| {
            let mut law = FwTempo::default();
            assert_eq!(law.tick(0), None);
            law.tick(micros).map(|_| law.average)
        };
        // 24 kHz ticks: 6,292 us is 151 ticks, 6,291 us is 150
        assert_eq!(after(6_291), None);
        assert!((after(6_292).unwrap() - 486.04).abs() < 1e-9);
        // 104,125 us is 2499 ticks, 104,167 us is 2500
        assert!((after(104_125).unwrap() - 579.96).abs() < 1e-9);
        assert_eq!(after(104_167), None);
    }

    #[test]
    fn only_the_firmware_intervals_report() {
        let mut law = FwTempo::default();
        assert_eq!(law.tick(0), None, "no interval yet");
        // 25 and 397 BPM in microseconds per clock
        assert!(law.tick(100_000).is_some());
        assert!(law.tick(100_000 + 6_300).is_some());
        assert_eq!(law.tick(100_000 + 6_300 + 6_000), None, "417 BPM");
        assert_eq!(law.tick(1_000_000), None, "a gap");
        const { assert!(CLOCK_BPM_MIN > 24.0 && CLOCK_BPM_MAX < 398.0) };
    }
}
