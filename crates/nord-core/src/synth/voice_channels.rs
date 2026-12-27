//! The firmware's synth voice channels, shared by layers A, B and C (opt-in
//! `--synth-voice-channels`; `docs/research/synth-voice-channels.md`).
//!
//! VERIFIED (run, ARM harness v1.66): a key gives each sounding poly layer its own voice, A, B
//! then C on voices 0, 1, 2, and the next key takes the next never used ones
//! (`docs/research/synth-voice-channels.md`). VERIFIED (run, LLE): two layers of one key write the
//! lane phases of channels 0 and 1. Each channel starts from its own phase words
//! (`p_start_phases.rs`), so stacked layers do not start coherent.
//!
//! The engine hands the channel to a layer before its note-on ([`SynthLayer::next_channel`]).
//! Checks of the port: `layers_of_one_key_start_on_their_own_channels`
//! (`engine/voice_channels.rs`).

use super::lane_phases::{run_on, LaneRun};
use super::{NoteAge, SynthLayer, SynthOscMode};

/// The phases the last voice of a channel left behind.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Carried {
    pub(super) phases: [f32; 4],
    pub(super) run: LaneRun,
}

/// The channel the next note of a layer takes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ChannelStart {
    pub(crate) channel: usize,
    pub(crate) carried: Option<Carried>,
}

impl SynthLayer {
    /// The layer takes its start phases by firmware channel: the switch, the shared pool, the
    /// words of the OS update file, and a polyphonic Analog layer that plays keys itself.
    ///
    /// ASSUMED: Mono, Legato and arpeggiator layers keep channel 0 of their slot. The ARM harness
    /// puts such layers on separate DSPs or was not run for them.
    pub(crate) fn takes_channels(&self) -> bool {
        self.voice_channels
            && self.pooled()
            && !self.mono
            && !self.arp_consumes_notes()
            && self.osc_mode == SynthOscMode::Analog
            && self.stage_unison_phases.is_some()
    }

    /// The age of the note in `slot`, which names it among the channel's owners.
    pub(crate) fn note_of(&self, slot: usize) -> NoteAge {
        self.voices[slot].born
    }

    /// The voice in `slot` sounds with its key or a pedal holding it.
    pub(crate) fn holds(&self, slot: usize) -> bool {
        self.voices[slot].active && self.voices[slot].gate
    }

    /// The lane phases of the voice in `slot`, for the channel's next note.
    pub(crate) fn carried(&self, slot: usize) -> Carried {
        let v = &self.voices[slot];
        Carried {
            phases: v.uni_phase,
            run: v.lane_run,
        }
    }

    /// Lane phases a note on `start` begins with: what the channel's last voice left, run on to
    /// now, else the words of the image.
    pub(super) fn channel_phases(&self, start: ChannelStart) -> Option<[f32; 4]> {
        let first = self.stage_unison_phases.as_ref()?.lanes(start.channel)?;
        Some(match start.carried {
            None => first,
            Some(c) => {
                let idle = self.age_frame.saturating_sub(c.run.at);
                std::array::from_fn(|k| run_on(c.phases[k], c.run.inc[k], idle))
            }
        })
    }
}

/// Main oscillator phase of the voice in `slot`, for the engine's tests.
#[cfg(test)]
impl SynthLayer {
    pub(crate) fn start_phase(&self, slot: usize) -> f32 {
        self.voices[slot].phase
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::p_start_phases::tests::made_up;

    fn layer() -> SynthLayer {
        let mut s = SynthLayer::new(48_000.0);
        s.osc_mode = SynthOscMode::Analog;
        s.voice_channels = true;
        s.stage_unison_phases = Some(std::sync::Arc::new(made_up()));
        s
    }

    #[test]
    fn only_a_pooled_poly_analog_layer_with_the_words_takes_channels() {
        assert!(layer().takes_channels());
        let mut s = layer();
        s.voice_channels = false;
        assert!(!s.takes_channels());
        let mut s = layer();
        s.mono = true;
        assert!(!s.takes_channels());
        let mut s = layer();
        s.osc_mode = SynthOscMode::Fm;
        assert!(!s.takes_channels());
        let mut s = layer();
        s.stage_unison_phases = None;
        assert!(!s.takes_channels());
        let mut s = layer();
        s.set_fw_voice_pool(false);
        assert!(!s.takes_channels());
    }

    #[test]
    fn a_reused_channel_runs_on_from_its_last_note() {
        let mut s = layer();
        let start = |carried| ChannelStart {
            channel: 1,
            carried,
        };
        assert_eq!(s.channel_phases(start(None)).map(|p| p[0]), Some(0.0625));
        s.age_frame = 10;
        let carried = Carried {
            phases: [0.5; 4],
            run: LaneRun {
                inc: [0.01; 4],
                at: 5,
            },
        };
        let p = s.channel_phases(start(Some(carried))).unwrap();
        assert!((p[0] - 0.55).abs() < 1e-6, "{p:?}");
    }

    #[test]
    fn a_rendered_note_leaves_its_phase_for_the_channel() {
        let mut s = layer();
        s.next_channel = Some(ChannelStart {
            channel: 2,
            carried: None,
        });
        s.note_on(60, 100);
        let slot = s.channel_slot.expect("the note took a slot");
        for _ in 0..100 {
            s.render_frame();
        }
        let left = s.carried(slot);
        assert_eq!(left.run.at, s.age_frame);
        assert_eq!(left.phases[0], s.voices[slot].phase);
        assert!(left.run.inc[0] > 0.0);
    }
}
