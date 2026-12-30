//! External MIDI Clock (`0xF8`, 24 per quarter note) to Master Clock tempo.
//!
//! EMPIRICAL (manual OS v1.6x p.39-40, not compared with firmware): an external MIDI clock
//! overrides the Master Clock by itself. Everything numeric here is ASSUMED, see
//! [D1573](../../../docs/decisions/D1573-external-midi-clock-extern-arp-and-clav-rocker.md). Timestamps come
//! from the MIDI port, so audio buffering does not jitter the measurement. Nothing allocates.
//!
//! `NS4_MIDI_CLOCK_FW=1` takes the tempo estimator of the firmware instead ([`fw`]).

mod fw;

pub use fw::{CLOCK_BPM_MAX, CLOCK_BPM_MIN};

/// Clocks per quarter note. VERIFIED (`tools/check_measured_clock.py`, `tools/arm_master_clock.py`):
/// firmware `0xC023D914` computes BPM from `TICK_HZ = 24_000` ticks/s with `BPM_TICKS = 60_000`,
/// giving `24_000 * 60 / 60_000 = 24` clocks per quarter note (MIDI 1.0 Timing Clock). The firmware
/// evidence for the `60_000` numerator is `tools/arm_master_clock.py`; `check_measured_clock.py`
/// only checks that the Rust constants agree with each other.
pub const CLOCKS_PER_BEAT: usize = 24;
/// Status byte of the Timing Clock message. VERIFIED (`tools/check_measured_clock.py`): the OS
/// v1.66 MIDI parser real-time jump table (`0xC008D584`, indexed by `status - 0xF8`) dispatches
/// `0xF8` to a dedicated handler distinct from the undefined/no-op slots `0xF9` and `0xFD`.
pub const TIMING_CLOCK: u8 = 0xF8;
/// ASSUMED: a longer silence than this means the clock stopped; at 30 BPM, the Master Clock
/// minimum, clocks are 83 ms apart.
const GAP_US: u64 = 500_000;
/// ASSUMED: a tempo is reported every quarter of a beat, first after that many intervals.
const REPORT_EVERY: usize = CLOCKS_PER_BEAT / 4;
/// ASSUMED: the tempo is the mean over the last beat.
const WINDOW: usize = CLOCKS_PER_BEAT + 1;

#[derive(Debug, Clone)]
pub struct MidiClockFollower {
    stamps: [u64; WINDOW],
    /// Clocks since the last gap (saturates at [`WINDOW`]) and the next slot.
    count: usize,
    next: usize,
    since_report: usize,
    /// Opt-in firmware estimator; `None` is the one beat mean.
    firmware: Option<fw::FwTempo>,
}

impl Default for MidiClockFollower {
    fn default() -> Self {
        Self {
            stamps: [0; WINDOW],
            count: 0,
            next: 0,
            since_report: 0,
            firmware: None,
        }
    }
}

impl MidiClockFollower {
    /// The follower of the standalone MIDI port: the firmware estimator if `NS4_MIDI_CLOCK_FW=1`.
    pub fn from_env() -> Self {
        Self::with_firmware_law(std::env::var_os("NS4_MIDI_CLOCK_FW").is_some_and(|v| v == "1"))
    }

    /// `on` selects the firmware estimator.
    pub fn with_firmware_law(on: bool) -> Self {
        Self {
            firmware: on.then(fw::FwTempo::default),
            ..Self::default()
        }
    }

    /// One Timing Clock at `time_us` (any monotonic microsecond origin). Gives the tempo in BPM,
    /// within the Master Clock range `30..=300`, when one is due.
    ///
    /// With the firmware estimator every clock of an accepted interval reports, in
    /// [`CLOCK_BPM_MIN`]`..=`[`CLOCK_BPM_MAX`].
    pub fn tick(&mut self, time_us: u64) -> Option<f32> {
        if let Some(law) = self.firmware.as_mut() {
            return law.tick(time_us);
        }
        let last = self.stamps[(self.next + WINDOW - 1) % WINDOW];
        if self.count > 0 && (time_us < last || time_us - last > GAP_US) {
            *self = Self::default();
        }
        self.stamps[self.next] = time_us;
        self.next = (self.next + 1) % WINDOW;
        self.count = (self.count + 1).min(WINDOW);
        if self.count < 2 {
            return None;
        }
        self.since_report += 1;
        if self.since_report < REPORT_EVERY {
            return None;
        }
        self.since_report = 0;
        let first = self.stamps[(self.next + WINDOW - self.count) % WINDOW];
        let span = time_us.saturating_sub(first);
        if span == 0 {
            return None;
        }
        let beats = (self.count - 1) as f64 / CLOCKS_PER_BEAT as f64;
        Some((beats * 60.0e6 / span as f64).clamp(30.0, 300.0) as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feeds `clocks` clocks of `bpm` from `start`; returns the reports and the end time.
    fn run(f: &mut MidiClockFollower, start: u64, bpm: f64, clocks: u64) -> (Vec<f32>, u64) {
        let step = 60.0e6 / (bpm * CLOCKS_PER_BEAT as f64);
        let at = |i: u64| start + (i as f64 * step) as u64;
        let out = (0..clocks).filter_map(|i| f.tick(at(i))).collect();
        (out, at(clocks))
    }

    #[test]
    fn a_steady_clock_gives_its_tempo() {
        let mut f = MidiClockFollower::default();
        let (out, _) = run(&mut f, 1_000, 126.0, 96);
        assert_eq!(out.len(), 95 / REPORT_EVERY);
        assert!(out.iter().all(|b| (b - 126.0).abs() < 0.05), "{out:?}");
    }

    #[test]
    fn a_tempo_change_is_followed_within_a_beat() {
        let mut f = MidiClockFollower::default();
        let (_, end) = run(&mut f, 0, 90.0, 48);
        let (out, _) = run(&mut f, end, 150.0, 36);
        assert!((out.last().unwrap() - 150.0).abs() < 0.05, "{out:?}");
    }

    #[test]
    fn a_stopped_clock_starts_over_and_the_range_is_clamped() {
        let mut f = MidiClockFollower::default();
        let (_, end) = run(&mut f, 0, 120.0, 30);
        let (out, _) = run(&mut f, end + 2 * GAP_US, 60.0, 7);
        assert_eq!(out.len(), 1);
        assert!((out[0] - 60.0).abs() < 0.05, "{out:?}");
        let mut fast = MidiClockFollower::default();
        assert_eq!(run(&mut fast, 0, 1_000.0, 7).0, [300.0]);
    }

    #[test]
    fn the_firmware_estimator_is_opt_in_and_reports_every_clock() {
        let mut off = MidiClockFollower::with_firmware_law(false);
        let mut on = MidiClockFollower::with_firmware_law(true);
        // 320 BPM: past the Master Clock range of the default follower
        assert_eq!(run(&mut off, 0, 320.0, 48).0.last(), Some(&300.0));
        let (out, _) = run(&mut on, 0, 320.0, 48);
        assert_eq!(out.len(), 47);
        assert!((out.last().unwrap() - 320.0).abs() < 2.0, "{out:?}");
    }
}
