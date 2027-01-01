//! Pedal speed from the controller values.
//!
//! A continuous pedal sends intermediate values, so the time it spends between leaving a stop and
//! crossing the switching point is how fast the foot moved. A switch pedal jumps in one message and
//! reads as fast.

/// Travel time that halves the speed.
/// ASSUMED: a quick foot crosses the pedal in well under 0.1 s, a deliberate one in about 0.3 s.
const HALF_SPEED_TRAVEL_S: f32 = 0.12;

/// Values at or beyond these are "at rest" against a stop.
/// ASSUMED: a few steps of slack for a worn or noisy potentiometer.
const REST_UP: u8 = 4;
const REST_DOWN: u8 = 123;

/// A pedal that stays still this long has stopped: the next value starts a new movement.
/// ASSUMED: longer than the gap between two messages of a moving continuous pedal.
const PAUSE_S: f32 = 0.25;

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Travel {
    value: u8,
    rising: bool,
    started_at: u64,
    changed_at: u64,
}

impl Travel {
    /// Feeds a controller value seen at frame `now`. A movement starts when the pedal leaves a
    /// stop, turns round or moves again after a pause.
    pub(super) fn observe(&mut self, value: u8, now: u64, sample_rate: f32) {
        // The same value arrives twice (raw message, then the pedal router): not a movement.
        if value == self.value {
            return;
        }
        let rising = value > self.value;
        let resting = self.value <= REST_UP || self.value >= REST_DOWN;
        let paused = now.saturating_sub(self.changed_at) as f32 > PAUSE_S * sample_rate;
        if resting || paused || rising != self.rising {
            self.started_at = now;
        }
        self.value = value;
        self.rising = rising;
        self.changed_at = now;
    }

    /// Seconds the latest movement has taken so far; 0 for a single jump from a stop.
    pub(super) fn seconds(&self, sample_rate: f32) -> f32 {
        self.changed_at.saturating_sub(self.started_at) as f32 / sample_rate
    }

    /// Speed `0..=1` of the latest movement.
    pub(super) fn speed(&self, sample_rate: f32) -> f32 {
        let travel_s = self.seconds(sample_rate);
        HALF_SPEED_TRAVEL_S / (HALF_SPEED_TRAVEL_S + travel_s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: f32 = 48_000.0;

    fn moved(steps: &[(u8, u64)]) -> f32 {
        let mut t = Travel::default();
        for &(value, frame) in steps {
            t.observe(value, frame, FS);
        }
        t.speed(FS)
    }

    #[test]
    fn a_jump_is_fast_and_a_ramp_is_slow() {
        assert_eq!(moved(&[(127, 1000)]), 1.0);
        let ramp = [(10, 0), (25, 2400), (40, 4800), (55, 7200), (70, 9600)];
        assert!(moved(&ramp) < 0.5);
        let mut t = Travel::default();
        for (value, frame) in ramp {
            t.observe(value, frame, FS);
        }
        assert_eq!(t.seconds(FS), 0.2);
    }

    #[test]
    fn a_half_pedal_pause_or_turn_starts_a_new_movement() {
        // Parked at half for two seconds, then pressed to the floor at once.
        assert_eq!(moved(&[(30, 0), (50, 2400), (127, 96_000)]), 1.0);
        // Turned round without touching a stop.
        assert_eq!(moved(&[(30, 0), (60, 4800), (40, 7200)]), 1.0);
    }

    #[test]
    fn a_repeated_value_is_not_a_movement() {
        assert_eq!(moved(&[(127, 100), (127, 96_000)]), 1.0);
    }
}
