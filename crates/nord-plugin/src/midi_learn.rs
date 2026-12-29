//! MIDI learn in the plugin: bindings saved with the project, applied on the audio thread.
//!
//! The audio thread cannot set a host parameter, so a bound controller lays a **position over** the
//! parameter: the block sync reads that instead until the parameter itself moves (automation, a
//! knob). An open editor writes the position to the parameter, so the host sees and records it.
//! Spec: `midi-and-control.md` section 6.3.
//!
//! Real time: [`Learned`] is relaxed atomics, the table arrives through a bounded queue.

use nih_plug::params::persist::PersistentField;
use nih_plug::prelude::{NoteEvent, Param};
use nord_core::midi_learn::MidiMap;
use nord_gui::midi_learn::targets::{resolve, TARGETS};
use nord_gui::midi_learn::{AudioLink, LearnHub};
use serde::{Deserialize, Serialize};
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};
use std::sync::atomic::{AtomicU32, AtomicU64};

use crate::editor::index::ParamIndex;
use crate::editor::write::ParamWriter;
use crate::params::Stage4Params;

/// No position laid over the parameter; no packed pair of real values collides with it.
const EMPTY: u64 = u64::MAX;
/// The parameter's value is not yet known to the override.
const UNSEEN: u32 = u32::MAX;

fn pack(position: f32, baseline: u32) -> u64 {
    (u64::from(position.to_bits()) << 32) | u64::from(baseline)
}

/// Controller positions laid over host parameters, one per bindable control.
pub struct Learned {
    slots: [AtomicU64; TARGETS.len()],
    /// The normalized value the editor last wrote to each parameter, [`UNSEEN`] for none. It can
    /// arrive after the controller has moved on, so it does not count as a host move.
    written: [AtomicU32; TARGETS.len()],
}

impl Default for Learned {
    fn default() -> Self {
        Self {
            slots: std::array::from_fn(|_| AtomicU64::new(EMPTY)),
            written: std::array::from_fn(|_| AtomicU32::new(UNSEEN)),
        }
    }
}

impl Learned {
    /// Lays `position` over target `index`; `true` when nothing was there before.
    fn set(&self, index: usize, position: f32) -> bool {
        let old = self.slots[index].load(Relaxed);
        let baseline = if old == EMPTY {
            self.written[index].store(UNSEEN, Relaxed);
            UNSEEN
        } else {
            old as u32
        };
        self.slots[index].store(pack(position, baseline), Relaxed);
        old == EMPTY
    }

    /// The position over target `index`.
    pub(crate) fn position(&self, index: usize) -> Option<f32> {
        let slot = self.slots[index].load(Relaxed);
        (slot != EMPTY).then(|| f32::from_bits((slot >> 32) as u32))
    }

    /// The position to use instead of the parameter's `normalized` value. A parameter that moved
    /// since the controller did takes over again.
    fn over(&self, index: usize, normalized: f32) -> Option<f32> {
        let slot = self.slots[index].load(Relaxed);
        if slot == EMPTY {
            return None;
        }
        let position = f32::from_bits((slot >> 32) as u32);
        match slot as u32 {
            seen if seen == normalized.to_bits() => {}
            seen if seen == UNSEEN || self.written[index].load(Acquire) == normalized.to_bits() => {
                self.slots[index].store(pack(position, normalized.to_bits()), Relaxed)
            }
            _ => {
                self.slots[index].store(EMPTY, Relaxed);
                return None;
            }
        }
        Some(position)
    }

    /// Records that the editor is about to write `normalized` to target `index`. `false` when it
    /// already did, so a knob moved since keeps its value, and while the audio thread has not
    /// taken the last write yet: a second one on the way would make the first look like a host
    /// move.
    fn write_once(&self, index: usize, normalized: f32) -> bool {
        let sent = normalized.to_bits();
        let last = self.written[index].load(Relaxed);
        if last == sent || (last != UNSEEN && self.slots[index].load(Relaxed) as u32 != last) {
            return false;
        }
        self.written[index].store(sent, Release);
        true
    }

    pub(crate) fn hash(&self, h: &mut impl std::hash::Hasher) {
        for slot in &self.slots {
            h.write_u64(slot.load(Relaxed) >> 32);
        }
    }

    /// A program load owns the values again.
    pub(crate) fn release(&self) {
        for slot in &self.slots {
            slot.store(EMPTY, Relaxed);
        }
    }
}

/// The `midi-learn` persist key: the bindings.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SavedMap(pub MidiMap);

/// The bindings and the positions, kept in the parameters. Only the bindings are saved.
#[derive(Default)]
pub struct PluginLearn {
    pub hub: LearnHub,
    pub learned: Learned,
}

impl PluginLearn {
    /// The value of bindable parameter `id` for the engine: the controller's if it moved last.
    pub(crate) fn value<P: Param>(&self, id: &str, param: &P) -> P::Plain {
        resolve(id)
            .and_then(|i| {
                let normalized = param.unmodulated_normalized_value();
                self.learned.over(usize::from(i), normalized)
            })
            .map_or_else(|| param.modulated_plain_value(), |v| param.preview_plain(v))
    }
}

impl<'a> PersistentField<'a, SavedMap> for PluginLearn {
    fn set(&self, saved: SavedMap) {
        self.hub.set_map(saved.0);
        self.learned.release();
    }

    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&SavedMap) -> R,
    {
        f(&SavedMap(self.hub.map()))
    }
}

impl<'a> PersistentField<'a, SavedMap> for std::sync::Arc<PluginLearn> {
    fn set(&self, saved: SavedMap) {
        self.as_ref().set(saved);
    }

    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&SavedMap) -> R,
    {
        self.as_ref().map(f)
    }
}

/// Handles a host event on the audio thread. `true` when learn mode or a binding took it, so
/// neither engine must see it.
pub(crate) fn take_event(
    link: &mut AudioLink,
    params: &Stage4Params,
    event: &NoteEvent<()>,
) -> bool {
    let Some(event) = crate::midi::to_core_midi_event(event) else {
        return false;
    };
    link.on_midi(event, |target, position| {
        let index = usize::from(target);
        // A loaded program holds its parameters until the host drives them: so does this.
        if params.midi_learn.learned.set(index, position) {
            params.program_hold.arm_controller(TARGETS[index].id);
        }
    })
}

/// A program or preset load owns the values again: drops every controller position.
pub(crate) fn release(params: &Stage4Params) {
    params.midi_learn.learned.release();
    params.program_hold.release_controllers();
}

/// Writes every position the parameter does not hold yet, once (open editor, GUI thread): the
/// host sees the move and records it.
pub(crate) fn write_to_host(
    learn: &PluginLearn,
    index: &ParamIndex,
    writer: &mut impl ParamWriter,
) {
    for (i, target) in TARGETS.iter().enumerate() {
        let (Some(position), Some(ptr)) = (learn.learned.position(i), index.ptr(target.id)) else {
            continue;
        };
        // SAFETY: the pointers come from the params the editor keeps alive beside the index.
        let (wanted, current, arrives) = unsafe {
            let wanted = ptr.preview_plain(position);
            // What the parameter reads once written: nih-plug snaps through the plain value.
            let sent = ptr.preview_normalized(wanted);
            let arrives = ptr.preview_normalized(ptr.preview_plain(sent));
            (wanted, ptr.unmodulated_plain_value(), arrives)
        };
        if wanted != current && learn.learned.write_once(i, arrives) {
            writer.write_id(target.id, wanted);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::program_hold::Group;
    use nord_core::engine::Stage4Engine;
    use nord_core::midi_learn::{Binding, Source};
    use std::sync::Arc;

    fn cc(value: f32) -> NoteEvent<()> {
        NoteEvent::MidiCC {
            timing: 0,
            channel: 0,
            cc: 20,
            value,
        }
    }

    fn bound(id: &str) -> (Arc<Stage4Params>, AudioLink, Stage4Engine) {
        let params = Arc::new(Stage4Params::default());
        params.program_hold.bind(&params);
        let mut map = MidiMap::default();
        let source = Source::Cc {
            channel: None,
            controller: 20,
        };
        map.bind(Binding::new(source, id)).unwrap();
        params.midi_learn.hub.set_map(map);
        let link = params.midi_learn.hub.connect();
        (params, link, Stage4Engine::new(48_000.0))
    }

    #[test]
    fn a_bound_controller_drives_the_engine_until_the_parameter_moves() {
        let (params, mut link, mut engine) = bound("rotary_drive");
        assert!(take_event(&mut link, &params, &cc(1.0)));
        for _ in 0..2 {
            params.sync_to_engine(&mut engine);
            assert_eq!(engine.organ_a.rotary_drive, 1.0, "it holds across blocks");
        }
        let learned = &params.midi_learn.learned;
        let index = usize::from(resolve("rotary_drive").unwrap());
        let parameter = params.rotary_drive.unmodulated_normalized_value();
        assert_eq!(
            learned.over(index, parameter + 0.25),
            None,
            "the host moved"
        );
        params.sync_to_engine(&mut engine);
        assert_eq!(engine.organ_a.rotary_drive, params.rotary_drive.value());
    }

    #[test]
    fn a_bound_controller_wins_over_a_loaded_program_until_the_next_load() {
        let (params, mut link, mut engine) = bound("organ_a_level");
        params.program_hold.hold(Group::PROGRAM);
        engine.layer_levels[0].base = 0.3;
        engine.layer_levels[1].base = 0.4;
        params.sync_to_engine(&mut engine);
        assert_eq!(engine.layer_levels[0].base, 0.3);
        take_event(&mut link, &params, &cc(1.0));
        params.sync_to_engine(&mut engine);
        let master = params.master_level.value();
        assert_eq!(engine.layer_levels[0].base, master);
        assert_eq!(
            engine.layer_levels[1].base, 0.4,
            "others stay the program's"
        );
    }

    #[test]
    fn the_bindings_are_saved_with_the_plugin_state() {
        use nih_plug::prelude::Params;
        let (saved, ..) = bound("master_level");
        let fields = saved.serialize_fields();
        let fresh = Stage4Params::default();
        fresh.deserialize_fields(&fields);
        assert_eq!(fresh.midi_learn.hub.map(), saved.midi_learn.hub.map());
        assert_eq!(fresh.midi_learn.hub.map().bindings().len(), 1);
    }

    #[test]
    fn an_open_editor_writes_the_position_to_the_parameter() {
        #[derive(Default)]
        struct Writes(Vec<(String, f32)>);
        impl ParamWriter for Writes {
            fn write(&mut self, _: &crate::editor::write::ParamWrite) -> bool {
                false
            }
            fn write_id(&mut self, id: &str, plain: f32) -> bool {
                self.0.push((id.to_string(), plain));
                true
            }
        }
        let (params, mut link, _) = bound("rotary_speed_fast");
        let index = ParamIndex::new(params.as_ref());
        let mut writes = Writes::default();
        write_to_host(&params.midi_learn, &index, &mut writes);
        assert!(writes.0.is_empty());
        take_event(&mut link, &params, &cc(1.0));
        write_to_host(&params.midi_learn, &index, &mut writes);
        write_to_host(&params.midi_learn, &index, &mut writes);
        assert_eq!(writes.0, vec![("rotary_speed_fast".to_string(), 1.0)]);
    }

    #[test]
    fn a_late_editor_write_keeps_the_newer_position() {
        let learned = Learned::default();
        learned.set(0, 0.25);
        assert_eq!(learned.over(0, 0.8), Some(0.25));
        assert!(learned.write_once(0, 0.25));
        assert!(!learned.write_once(0, 0.25), "a knob moved since keeps it");
        learned.set(0, 0.5);
        assert_eq!(learned.over(0, 0.25), Some(0.5), "the editor's write");
        assert_eq!(learned.over(0, 0.25), Some(0.5));
        assert_eq!(learned.over(0, 0.8), None, "the host moved");
        learned.set(0, 0.5);
        assert!(learned.write_once(0, 0.25), "a new override writes again");
    }

    #[test]
    fn a_second_editor_write_waits_until_the_first_arrived() {
        let learned = Learned::default();
        learned.set(0, 0.25);
        assert_eq!(learned.over(0, 0.8), Some(0.25));
        assert!(learned.write_once(0, 0.25));
        learned.set(0, 0.5);
        assert!(!learned.write_once(0, 0.5), "one write on the way");
        assert_eq!(learned.over(0, 0.25), Some(0.5), "the first arrives");
        assert!(learned.write_once(0, 0.5));
        learned.set(0, 0.75);
        assert_eq!(learned.over(0, 0.25), Some(0.75), "not there yet");
        assert_eq!(learned.over(0, 0.5), Some(0.75), "the second arrives");
    }

    #[test]
    fn a_controller_position_is_not_saved_as_an_edit() {
        let (params, mut link, mut engine) = bound("organ_b_level");
        params.program_hold.hold(Group::PROGRAM);
        engine.layer_levels[1].base = 0.6;
        take_event(&mut link, &params, &cc(0.8));
        params.sync_to_engine(&mut engine);
        assert_ne!(engine.layer_levels[1].base, 0.6, "the controller drives");
        let saved = || params.program_hold.moved_handle().moved(false).unwrap();
        assert!(saved().is_empty(), "{:?}", saved());

        // a reopened project keeps the program's level, not the parameter's own value
        let fresh = Arc::new(Stage4Params::default());
        fresh.program_hold.bind(&fresh);
        fresh.program_hold.moved_handle().restore(Some(&saved()));
        fresh.program_hold.hold(Group::PROGRAM);
        fresh.program_hold.arm(Group::PROGRAM);
        let mut reopened = Stage4Engine::new(48_000.0);
        reopened.layer_levels[1].base = 0.6;
        fresh.sync_to_engine(&mut reopened);
        assert_eq!(reopened.layer_levels[1].base, 0.6);

        // a load that writes another layer keeps no controller level either
        release(&params);
        params.program_hold.hold_keeping_levels(Group::PROGRAM, 0b1);
        assert!(saved().is_empty(), "{:?}", saved());
        engine.layer_levels[1].base = 0.3;
        params.sync_to_engine(&mut engine);
        assert_eq!(engine.layer_levels[1].base, 0.3);
    }

    #[test]
    fn a_bound_fader_moves_its_drawbar_and_a_button_its_layer() {
        let (params, mut link, mut engine) = bound("drawbar_b_3_8");
        take_event(&mut link, &params, &cc(0.5));
        params.sync_to_engine(&mut engine);
        assert_eq!(engine.organ_b.drawbars[2], 4);
        assert_ne!(engine.organ_a.drawbars[2], 4);

        let (params, mut link, mut engine) = bound("synth_b_enabled");
        take_event(&mut link, &params, &cc(1.0));
        params.sync_to_engine(&mut engine);
        assert!(engine
            .scene
            .is_layer_active(nord_core::morph::LayerId::SynthB));
        take_event(&mut link, &params, &cc(0.0));
        params.sync_to_engine(&mut engine);
        assert!(!engine
            .scene
            .is_layer_active(nord_core::morph::LayerId::SynthB));
    }

    #[test]
    fn every_bindable_control_is_a_host_parameter() {
        let params = Stage4Params::default();
        let index = ParamIndex::new(&params);
        for target in TARGETS {
            assert!(index.contains(target.id), "{}", target.id);
        }
    }

    #[test]
    fn unbound_and_note_events_are_left_alone() {
        let (params, mut link, _) = bound("master_level");
        let note = NoteEvent::NoteOn {
            timing: 0,
            voice_id: None,
            channel: 0,
            note: 60,
            velocity: 0.8,
        };
        assert!(!take_event(&mut link, &params, &note));
        let other = NoteEvent::MidiCC {
            timing: 0,
            channel: 0,
            cc: 21,
            value: 1.0,
        };
        assert!(!take_event(&mut link, &params, &other));
    }
}
