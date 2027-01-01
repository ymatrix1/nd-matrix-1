//! Applies the program's KB Hold (on by default, `--legacy-program-kb-hold`) and pitch stick
//! switches and ranges (on by default, `--legacy-program-performance`).
//!
//! Spec: `docs/specs/midi-and-control.md`, evidence `docs/research/program-performance.md`.

use super::*;

const SYNTH: [LayerId; 3] = [LayerId::SynthA, LayerId::SynthB, LayerId::SynthC];

impl Stage4Engine {
    /// Applies what the loaded program stores: the Synth KB Hold state while
    /// [`Stage4Engine::program_kb_hold`] or [`Stage4Engine::program_performance`] is set, and the
    /// pitch stick routing and Synth bend ranges while `program_performance` is set. Allocation
    /// free.
    pub(super) fn apply_program_performance(&mut self) {
        if !self.routing.loaded {
            return;
        }
        if self.program_kb_hold || self.program_performance {
            self.apply_stored_kb_hold();
        }
        if self.program_performance {
            self.apply_stored_pstick();
        }
    }

    /// A layer holds when the program's KB Hold is on and the layer follows it (the engine's
    /// `kb_hold_exclude` is the negated layer switch). A layer that stops holding releases its
    /// latched notes on the next frame.
    fn apply_stored_kb_hold(&mut self) {
        let f = self.routing.performance;
        for (i, synth) in [&mut self.synth_a, &mut self.synth_b, &mut self.synth_c]
            .into_iter()
            .enumerate()
        {
            synth.perf.kb_hold = f.kb_hold;
            synth.perf.kb_hold_exclude = !f.synth_hold_layer[i];
        }
    }

    fn apply_stored_pstick(&mut self) {
        let f = self.routing.performance;
        let p = &mut self.pedals.pstick;
        p[..2].fill(f.organ_pstick);
        p[2..4].copy_from_slice(&f.piano_pstick);
        p[4..].copy_from_slice(&f.synth_pstick);
        for (i, layer) in SYNTH.into_iter().enumerate() {
            let index = usize::from(f.synth_range_index[i]).min(PSTICK_RANGE_LIST.len() - 1);
            // refreshes the bend routing of every layer
            self.set_pstick_range(layer, PSTICK_RANGE_LIST[index]);
        }
    }

    /// Switches the program KB Hold on or off. Turning it on applies the loaded program at once;
    /// turning it off drops the hold the program set. Setting it again keeps panel edits.
    pub fn set_program_kb_hold(&mut self, on: bool) {
        if std::mem::replace(&mut self.program_kb_hold, on) == on {
            return;
        }
        if on {
            self.apply_program_performance();
        } else if self.routing.loaded && !self.program_performance {
            for synth in [&mut self.synth_a, &mut self.synth_b, &mut self.synth_c] {
                synth.perf.kb_hold = false;
                synth.perf.kb_hold_exclude = false;
            }
        }
    }

    /// Switches the program performance state on or off. Turning it from off to on applies the
    /// loaded program at once; setting it again, or off, leaves the state (and panel edits) as is.
    pub fn set_program_performance(&mut self, on: bool) {
        let was = std::mem::replace(&mut self.program_performance, on);
        if !was {
            self.apply_program_performance();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cbin::program_perf::PerformanceFlags;
    use crate::cbin::ProgramDecoded;

    fn program() -> ProgramDecoded {
        let mut prog = ProgramDecoded::default();
        prog.global.performance = PerformanceFlags {
            organ_pstick: true,
            piano_pstick: [true, false],
            synth_pstick: [false, true, true],
            synth_range_index: [8, 1, 7],
            kb_hold: true,
            synth_hold_layer: [true, false, true],
        };
        prog
    }

    #[test]
    fn without_the_performance_switch_a_program_sets_the_hold_only() {
        let mut e = Stage4Engine::new(48_000.0);
        e.set_program_performance(false);
        let before = (e.pedals.pstick, e.pedals.pstick_range);
        e.apply_program(&program());
        assert_eq!((e.pedals.pstick, e.pedals.pstick_range), before);
        assert!(e.synth_a.perf.kb_hold && !e.synth_a.perf.kb_hold_exclude);
        assert!(e.synth_b.perf.kb_hold_exclude);
    }

    fn key(e: &mut Stage4Engine, on: bool) {
        let (channel, note) = (0, 60);
        e.handle_midi(if on {
            MidiEvent::NoteOn {
                channel,
                note,
                velocity: 100,
            }
        } else {
            MidiEvent::NoteOff {
                channel,
                note,
                velocity: 0,
            }
        });
    }

    #[test]
    fn a_program_hold_keeps_the_note_until_the_hold_or_the_program_goes() {
        let mut held = program();
        held.synth.layer_a.enabled = true;
        for release_by_switch in [true, false] {
            let mut e = Stage4Engine::new(48_000.0);
            e.apply_program(&held);
            key(&mut e, true);
            key(&mut e, false);
            assert_eq!(e.synth_a.gated_voices(), 1);
            if release_by_switch {
                e.synth_a.perf.kb_hold = false; // the Hold chip / `synthg_kb_hold`
            } else {
                e.apply_program(&ProgramDecoded::default());
            }
            e.render_frame();
            assert_eq!(e.synth_a.gated_voices(), 0);
        }
    }

    #[test]
    fn switched_off_a_program_changes_nothing() {
        let mut e = Stage4Engine::new(48_000.0);
        e.set_program_kb_hold(false);
        e.set_program_performance(false);
        let before = (e.pedals.pstick, e.pedals.pstick_range);
        e.apply_program(&program());
        assert_eq!((e.pedals.pstick, e.pedals.pstick_range), before);
        assert!(!e.synth_a.perf.kb_hold);
        e.set_program_kb_hold(true);
        assert!(e.synth_a.perf.kb_hold, "applied to the loaded program");
        e.set_program_kb_hold(false);
        assert!(!e.synth_a.perf.kb_hold);
    }

    #[test]
    fn on_a_program_sets_pstick_range_and_hold() {
        let mut e = Stage4Engine::new(48_000.0);
        e.set_program_performance(true);
        e.apply_program(&program());
        assert_eq!(
            e.pedals.pstick,
            [true, true, true, false, false, true, true]
        );
        assert_eq!(e.pstick_range_semitones(LayerId::SynthA), -12);
        assert_eq!(e.pstick_range_semitones(LayerId::SynthC), 12);
        assert!(e.synth_a.perf.kb_hold && !e.synth_a.perf.kb_hold_exclude);
        assert!(e.synth_b.perf.kb_hold_exclude);
    }

    #[test]
    fn undo_and_live_recall_bring_the_pitch_stick_back() {
        let mut e = Stage4Engine::new(48_000.0);
        e.set_program_performance(true);
        e.apply_program(&program());
        let first = (e.pedals.pstick, e.pedals.pstick_range);
        let mut state = e.capture_state();
        let mut other = program();
        other.global.performance = PerformanceFlags::default();
        other.global.performance.synth_pstick = [false; 3];
        e.apply_program(&other);
        let second = (e.pedals.pstick, e.pedals.pstick_range);
        assert_ne!(first, second);
        // Undo / Redo on the audio thread swaps, Live recall applies.
        e.swap_state(&mut state, StateMask::ALL);
        assert_eq!((e.pedals.pstick, e.pedals.pstick_range), first);
        e.swap_state(&mut state, StateMask::ALL);
        assert_eq!((e.pedals.pstick, e.pedals.pstick_range), second);
        e.apply_state(state);
        assert_eq!((e.pedals.pstick, e.pedals.pstick_range), first);
    }

    #[test]
    fn by_default_a_program_sets_the_pitch_stick_and_range() {
        let mut e = Stage4Engine::new(48_000.0);
        e.apply_program(&program());
        assert!(!e.pedals.pstick[4] && e.pedals.pstick[5]);
        assert_eq!(e.pstick_range_semitones(LayerId::SynthA), -12);
    }

    #[test]
    fn off_a_recall_leaves_the_pitch_stick_alone() {
        let mut e = Stage4Engine::new(48_000.0);
        e.set_program_performance(false);
        let mut state = e.capture_state();
        e.pedals.pstick = [true; 7];
        e.swap_state(&mut state, StateMask::ALL);
        assert_eq!(e.pedals.pstick, [true; 7]);
        e.apply_state(state);
        assert_eq!(e.pedals.pstick, [true; 7]);
    }

    /// Engine with KB Hold on Synth A and one note played and let go.
    fn latched() -> Stage4Engine {
        let mut e = Stage4Engine::new(48_000.0);
        e.synth_a.perf.kb_hold = true;
        e.scene.scene_1_mask = 0b0001_0000;
        e.handle_midi(MidiEvent::NoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
        });
        e.handle_midi(MidiEvent::NoteOff {
            channel: 0,
            note: 60,
            velocity: 0,
        });
        assert_eq!(e.synth_a.gated_voices(), 1, "KB Hold keeps the note");
        e
    }

    #[test]
    fn panic_releases_the_latched_notes() {
        let mut e = latched();
        e.panic();
        assert_eq!(e.synth_a.gated_voices(), 0);
        assert!(e.synth_a.perf.kb_hold, "the switch itself stays on");
    }

    #[test]
    fn a_stored_snapshot_carries_no_latched_note() {
        let e = latched();
        assert_eq!(e.capture_state().synth_a.gated_voices(), 0);
        let mut state = e.capture_state();
        state.synth_a = e.synth_a.clone();
        state.release_voices(StateMask::ALL);
        assert_eq!(state.synth_a.gated_voices(), 0);
        assert_eq!(
            e.synth_a.gated_voices(),
            1,
            "the sounding layer is untouched"
        );
    }

    #[test]
    fn switching_on_again_keeps_the_panel_edits() {
        let mut e = Stage4Engine::new(48_000.0);
        e.set_program_performance(true);
        e.apply_program(&program());
        e.synth_a.perf.kb_hold = false;
        e.pedals.pstick = [false; 7];
        e.set_program_performance(true);
        assert!(!e.synth_a.perf.kb_hold);
        assert_eq!(e.pedals.pstick, [false; 7]);
    }

    #[test]
    fn switching_on_after_the_load_applies_the_loaded_program() {
        let mut e = Stage4Engine::new(48_000.0);
        e.set_program_performance(false);
        e.set_program_kb_hold(false);
        e.apply_program(&program());
        e.set_program_performance(true);
        assert!(e.synth_c.perf.kb_hold);
    }
}
