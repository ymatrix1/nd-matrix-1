//! Phases of the single-oscillator stage lanes across notes under `--synth-stage-unison`
//! (`docs/research/synth-lane-phases.md`, D1610).
//!
//! VERIFIED (run, LLE, OS v1.66): the lane phases belong to the voice channel. A channel starts
//! from the words of the DSP image (read from the user's OS update file, `p_start_phases.rs`),
//! runs on after the release, and a later note on it does not restart them.
//! Checks: the image words by `the_update_file_has_a_table_per_channel` (needs `NS4_WAVE_TABLES`);
//! the port of the run-on by `a_slot_starts_from_its_words_and_runs_on_after_the_note`. The LLE
//! runs themselves are recorded in the research note.
//!
//! ASSUMED: engine voice slot `c` of every layer is channel `c`, and an idle channel runs on at
//! the increments of its last frame.

use super::{SynthLayer, SynthOscMode};

/// What a voice slot needs to run its lanes on while it is not rendered.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct LaneRun {
    /// Cycles per frame of each lane at the last rendered frame; all zero before the first.
    pub(super) inc: [f32; 4],
    /// Layer frame after the last rendered one.
    pub(super) at: u64,
}

/// `phase` moved on by `frames` frames of `inc` cycles each.
pub(super) fn run_on(phase: f32, inc: f32, frames: u64) -> f32 {
    // the product in `f64`: an `f32` loses the fraction after a few seconds of idle
    let p = (f64::from(phase) + f64::from(inc) * frames as f64).fract() as f32;
    // `fract` of a value just under 1 can round up to 1.0 in `f32`
    if p < 1.0 {
        p
    } else {
        0.0
    }
}

impl SynthLayer {
    /// The lane phases a note on voice slot `idx` starts from, or `None` to keep the placeholder
    /// start (switch off, another mode, or no tables from the OS update file).
    pub(super) fn lane_start(&self, idx: usize) -> Option<[f32; 4]> {
        if !self.stage_unison || self.osc_mode != SynthOscMode::Analog {
            return None;
        }
        let first = self.stage_unison_phases.as_ref()?.lanes(idx)?;
        let v = &self.voices[idx];
        if v.lane_run == LaneRun::default() {
            return Some(first);
        }
        let idle = self.lane_clock.saturating_sub(v.lane_run.at);
        Some(std::array::from_fn(|k| {
            run_on(v.uni_phase[k], v.lane_run.inc[k], idle)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_on_keeps_the_fraction_of_a_long_idle() {
        assert_eq!(run_on(0.25, 0.5, 1), 0.75);
        assert_eq!(run_on(0.25, 0.5, 3), 0.75);
        // an hour at 48 kHz
        let p = run_on(0.0, 0.25, 172_800_001);
        assert_eq!(p, 0.25);
        assert!(run_on(0.999_999_9, 0.999_999_9, 7) < 1.0);
    }

    #[test]
    fn without_tables_or_switch_a_note_keeps_the_placeholder_start() {
        let mut s = SynthLayer::new(48_000.0);
        assert_eq!(s.lane_start(0), None);
        s.stage_unison = true;
        assert_eq!(s.lane_start(0), None);
    }

    /// Lane phases as `lanes_from_sram` expects them: channel `c` is `c` times channel 1.
    fn layer() -> SynthLayer {
        use crate::synth::{stage_unison, type_of, FwStage, SynthChain};
        let mut s = SynthLayer::new(48_000.0);
        s.chain = SynthChain::FirmwareStrip;
        s.osc_mode = SynthOscMode::Analog;
        s.strip_stage = FwStage::from_category_wave(3, 2);
        s.stage_unison_words = stage_unison(type_of(3, 2).unwrap());
        s.stage_unison = true;
        s.unison = 3;
        s.stage_unison_phases = Some(std::sync::Arc::new(
            crate::synth::p_start_phases::tests::made_up(),
        ));
        s
    }

    #[test]
    fn a_slot_starts_from_its_words_and_runs_on_after_the_note() {
        let mut s = layer();
        assert_eq!(s.lane_start(0), Some([0.0; 4]));
        assert_eq!(s.lane_start(1), Some([0.0625, 0.125, 0.1875, 0.25]));
        s.note_on(60, 100);
        assert_eq!(s.voices[0].uni_phase, [0.0; 4]);
        for _ in 0..100 {
            s.render_frame();
        }
        s.note_off(60);
        while s.voices[0].active {
            s.render_frame();
        }
        let (end, run) = (s.voices[0].uni_phase, s.voices[0].lane_run);
        assert!(run.inc.iter().all(|&i| i > 0.0), "{run:?}");
        for _ in 0..1000 {
            s.render_frame();
        }
        let want = std::array::from_fn(|k| run_on(end[k], run.inc[k], s.lane_clock - run.at));
        assert_eq!(s.lane_start(0), Some(want));
        assert_ne!(want, [0.0; 4]);
    }
}
