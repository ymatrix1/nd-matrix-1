//! MST CLK tap tempo / KBS (manual p.40) and TRANSP ON/SET.

use super::model::KbsMode;

/// A gap longer than this restarts the tap sequence.
///
/// ASSUMED: 2 s; the manual only says to tap at least four times (p.40).
pub const TAP_RESET_MS: u32 = 2000;
/// Taps needed before a tempo is derived (manual p.40: "a minimum of four times").
pub const MIN_TAPS: usize = 4;
/// Tempo range of the engine clock.
pub const BPM_RANGE: (f32, f32) = (30.0, 300.0);

/// Master Clock panel state.
#[derive(Debug, Clone, PartialEq)]
pub struct ClockUi {
    pub bpm: f32,
    pub kbs: KbsMode,
    /// Beat `0..4` of the engine clock (the lit box of the Master Clock popup).
    pub beat: u8,
    last_step: Option<u8>,
    taps: [u32; 8],
    count: usize,
}

impl Default for ClockUi {
    fn default() -> Self {
        Self {
            bpm: 120.0,
            kbs: KbsMode::Off,
            beat: 0,
            last_step: None,
            taps: [0; 8],
            count: 0,
        }
    }
}

impl ClockUi {
    /// A TAP at `now_ms`. Returns the new tempo once [`MIN_TAPS`] taps are in.
    pub fn tap(&mut self, now_ms: u32) -> Option<f32> {
        if self.count > 0 && now_ms.saturating_sub(self.taps[self.count - 1]) > TAP_RESET_MS {
            self.count = 0;
        }
        if self.count == self.taps.len() {
            self.taps.copy_within(1.., 0);
            self.count -= 1;
        }
        self.taps[self.count] = now_ms;
        self.count += 1;
        if self.count < MIN_TAPS {
            return None;
        }
        let span = self.taps[self.count - 1].saturating_sub(self.taps[0]) as f32;
        let avg = span / (self.count - 1) as f32;
        if avg <= 0.0 {
            return None;
        }
        self.bpm = (60_000.0 / avg).clamp(BPM_RANGE.0, BPM_RANGE.1);
        Some(self.bpm)
    }
}

/// TRANSP ON/SET state (manual p.40): +/-6 semitones, per program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TransposeUi {
    pub on: bool,
    pub semitones: i8,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_taps_at_500_ms_make_120_bpm() {
        let mut c = ClockUi::default();
        c.bpm = 90.0;
        assert_eq!(c.tap(0), None);
        assert_eq!(c.tap(500), None);
        assert_eq!(c.tap(1000), None);
        let bpm = c.tap(1500).unwrap();
        assert!((bpm - 120.0).abs() < 0.01, "{bpm}");
    }

    #[test]
    fn a_long_gap_restarts_the_sequence() {
        let mut c = ClockUi::default();
        for t in [0, 400, 800] {
            c.tap(t);
        }
        assert_eq!(
            c.tap(800 + TAP_RESET_MS + 1),
            None,
            "restarted: one tap only"
        );
    }
}
