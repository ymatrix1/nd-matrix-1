//! Virtual time: who owns time in the engine.
//!
//! One ARM timer tick is 1/24,000 s (D130). One DSP pass period (one bus tick) is two audio
//! frames at `F = 1,388,875 / 32` Hz (`dsp-frame-rate.md`, `nord_sharc::audio_clock`), so passes
//! per tick are `1,388,875 / 1,536,000`. The passes owed after `t` ticks are `floor(t * NUM / DEN)`: integer
//! arithmetic only, so equal inputs give equal pass schedules on every host.

/// Numerator of passes per ARM tick (`F / 2 / 24,000` with `F = 1,388,875 / 32` Hz and 2 frames
/// per pass, `dsp-frame-rate.md`).
///
/// The ratio is the nominal one. The ADSP `CLKIN` assumption (`audio_clock::MASTER_HALF_HZ`) is not
/// an input of it. Its inputs, with their tags:
///
/// * VERIFIED: `F = 44,444,000 / 1024` is the frame rate the firmware was written for
///   (`nord_sharc::audio_clock::MASTER_CLOCK_HZ`, `python tools/audio_clock.py arm`).
///   EMPIRICAL: the board runs at it within 500 ppm (`python tools/arp_clock.py`, the arpeggiator
///   step of one hardware recording, +202 +/- 200 ppm, `docs/research/audio-clock.md` s9).
/// * VERIFIED for PNO core 1: 2 frames per pass (`audio_clock::FRAMES_PER_PASS`, checked by
///   `pass_phase_checks::pno_core_1_writes_two_distinct_frames_per_pass` under `NS4_LLE_DIR`; the
///   arpeggiator step above agrees, 1 frame would halve it). ASSUMED for the other chips.
/// * VERIFIED as declared by the firmware: the ARM timer counts a 24 MHz input
///   (`tick_budget::TIMER_HZ`). EMPIRICAL, low confidence: the ARM crystal `Y1` reads `24.00x` in
///   board photos (`docs/research/more-recordings.md`). ASSUMED: its tolerance; not measured.
/// * ASSUMED: the two crystals do not drift against each other (D1709). They are independent, so
///   the hardware's long-run ratio differs from this one by their tolerances.
///
/// The integer arithmetic is cross-checked by
/// `the_ratio_is_the_derived_audio_clock_over_the_arm_tick` and
/// `assumption_cross_checks.rs::pass_ratio_matches_exact_master_clock_arithmetic`.
pub const PASS_NUM: u64 = 1_388_875;
/// Denominator of passes per ARM tick (`tools/arm_dsp_link.py` `PASS_DEN`); provenance as
/// [`PASS_NUM`].
pub const PASS_DEN: u64 = 1_536_000;

/// Passes elapsed after `ticks` ARM timer ticks.
pub fn passes_due(ticks: u64) -> u64 {
    ticks * PASS_NUM / PASS_DEN
}

/// Counts ARM ticks and the passes already run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    pub ticks: u64,
    pub passes: u64,
}

impl Clock {
    /// Advances one ARM tick; returns the DSP passes now owed.
    pub fn tick(&mut self) -> u64 {
        self.ticks += 1;
        let owed = passes_due(self.ticks) - self.passes;
        self.passes += owed;
        owed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_python_harness_values() {
        // 1 tick: 0 passes (0.9042), 2 ticks: 1, 24,000 ticks (1 s): 21,701 passes
        assert_eq!(passes_due(1), 0);
        assert_eq!(passes_due(2), 1);
        assert_eq!(passes_due(24_000), 21_701);
    }

    #[test]
    fn the_ratio_is_the_derived_audio_clock_over_the_arm_tick() {
        // `audio_clock` is the one place the frame rate and frames per pass live; this integer
        // ratio must stay its exact value (`F / 2 / 24,000`, no rounding anywhere)
        use nord_sharc::audio_clock::{FRAMES_PER_PASS, FRAME_RATE_HZ};
        let passes_per_s = FRAME_RATE_HZ / f64::from(FRAMES_PER_PASS);
        assert_eq!(PASS_NUM as f64 / PASS_DEN as f64, passes_per_s / 24_000.0);
        assert_eq!(passes_per_s, 21_701.171_875);
    }

    #[test]
    fn ticks_hand_out_passes_without_drift() {
        let mut c = Clock::default();
        let total: u64 = (0..24_000).map(|_| c.tick()).sum();
        assert_eq!((total, c.passes, c.ticks), (21_701, 21_701, 24_000));
        assert!(
            (0..100).all(|_| c.tick() <= 1),
            "never more than one pass per tick"
        );
    }
}
