//! Caps egui passes at [`MAX_RATE_HZ`] (nd matrix 1, `ns4-4ok5`).
//!
//! The window ticks about every 15 ms (66 Hz) and input or an egui animation asks for a pass on
//! each tick. A skipped tick loses nothing: the input stays queued for the next pass and the change
//! probe is not asked.

use std::time::{Duration, Instant};

/// Highest rate of egui passes (`ns4-4ok5`: repaint at most 60 Hz).
pub const MAX_RATE_HZ: u32 = 60;

/// One pass slot.
pub const PERIOD: Duration = Duration::from_nanos(1_000_000_000 / MAX_RATE_HZ as u64);

/// Admits passes on a fixed 60 Hz schedule.
///
/// A schedule rather than a minimum spacing: with 15 ms ticks a 16.7 ms spacing would run every
/// second tick (33 Hz).
#[derive(Debug, Default)]
pub struct FrameCap {
    next: Option<Instant>,
}

impl FrameCap {
    /// Whether a pass may run at `now`.
    pub fn ready(&self, now: Instant) -> bool {
        self.next.is_none_or(|next| now >= next)
    }

    /// Record a pass that runs at `now`. A schedule that fell behind (idle) restarts from `now`,
    /// so no burst is owed.
    pub fn passed(&mut self, now: Instant) {
        let slot = self.next.map_or(now, |next| next + PERIOD);
        self.next = Some(slot.max(now));
    }
}
