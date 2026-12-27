//! The state shared by the MIDI input thread and the UI. Both are control threads, so a `Mutex`
//! is allowed; the audio thread never sees it.

use super::targets::{resolve, TARGETS};
use crate::audio::AudioCommand;
use crate::panel::Stage4PanelState;
use nord_core::midi::MidiEvent;
use nord_core::midi_learn::{capture, Binding, BindingTable, MidiMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Default)]
struct Inner {
    map: MidiMap,
    table: BindingTable,
    /// Control waiting for a physical control to be moved.
    learning: Option<&'static str>,
    /// Latest position per target the UI has not shown yet.
    pending: [Option<f32>; TARGETS.len()],
    /// Woken when there is something new to show.
    ui: Option<egui::Context>,
}

impl Inner {
    fn recompile(&mut self) {
        self.table = self.map.compile(resolve);
    }

    fn wake(&self) {
        if let Some(ui) = &self.ui {
            ui.request_repaint();
        }
    }
}

/// Cloneable handle.
#[derive(Clone, Default)]
pub struct LearnHub(Arc<Mutex<Inner>>);

impl LearnHub {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The bindings, for the settings file and the list.
    pub fn map(&self) -> MidiMap {
        self.lock().map.clone()
    }

    /// Replaces the bindings (restore, list edit, clear).
    pub fn set_map(&self, map: MidiMap) {
        let mut inner = self.lock();
        inner.map = map;
        inner.recompile();
    }

    /// Binds the next controller movement to control `id`; `false` when it cannot be bound.
    pub fn learn(&self, id: &str) -> bool {
        let target = resolve(id).map(|i| TARGETS[usize::from(i)].id);
        self.lock().learning = target;
        target.is_some()
    }

    pub fn cancel(&self) {
        self.lock().learning = None;
    }

    /// The control waiting to be bound.
    pub fn learning(&self) -> Option<&'static str> {
        self.lock().learning
    }

    /// One message from the controller. `true` when learn mode or a binding took it, so the
    /// engine must not see it; `send` gets the commands of the bound controls.
    pub fn on_midi(&self, event: MidiEvent, mut send: impl FnMut(AudioCommand)) -> bool {
        let mut inner = self.lock();
        if let (Some(target), Some(source)) = (inner.learning, capture(event)) {
            // A full map keeps waiting, so the user sees that nothing was bound.
            if inner.map.bind(Binding::new(source, target)).is_ok() {
                inner.learning = None;
                inner.recompile();
                inner.wake();
            }
            return true;
        }
        let mut moved = [None; TARGETS.len()];
        let taken = inner.table.apply(event, |target, position| {
            moved[usize::from(target)] = Some(position);
        });
        for (i, position) in moved.into_iter().enumerate() {
            if let Some(position) = position {
                inner.pending[i] = Some(position);
                send((TARGETS[i].command)(position));
            }
        }
        if taken {
            inner.wake();
        }
        taken
    }

    /// Moves the on-screen controls to where the controller put them. Once per UI frame.
    pub fn show(&self, ui: &egui::Context, state: &mut Stage4PanelState) {
        let mut inner = self.lock();
        inner.ui.get_or_insert_with(|| ui.clone());
        for (target, pending) in TARGETS.iter().zip(&mut inner.pending) {
            if let Some(position) = pending.take() {
                (target.show)(state, position);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::midi_learn::Source;

    fn control(value: u8) -> MidiEvent {
        MidiEvent::ControlChange {
            channel: 0,
            controller: 20,
            value,
        }
    }

    fn send(hub: &LearnHub, event: MidiEvent) -> (bool, Vec<AudioCommand>) {
        let mut sent = Vec::new();
        let taken = hub.on_midi(event, |c| sent.push(c));
        (taken, sent)
    }

    #[test]
    fn learn_binds_the_moved_control_and_then_drives_the_target() {
        let hub = LearnHub::default();
        assert!(!send(&hub, control(9)).0, "nothing bound yet");
        assert!(!hub.learn("no_such_control"));
        assert!(hub.learn("organ_a_level"));
        let (taken, sent) = send(&hub, control(9));
        assert!(taken && sent.is_empty(), "the learned movement only binds");
        assert_eq!(hub.learning(), None);
        assert!(matches!(
            hub.map().get("organ_a_level").map(|b| b.source),
            Some(Source::Cc { controller: 20, .. })
        ));

        let (taken, sent) = send(&hub, control(127));
        assert!(taken);
        assert!(matches!(sent[..], [AudioCommand::SetOrganLevel(v)] if v == 1.0));
        let mut state = Stage4PanelState::default();
        hub.show(&egui::Context::default(), &mut state);
        assert_eq!(state.organ_a_level, 1.0);
    }

    #[test]
    fn cancel_and_a_cleared_map_give_the_message_back() {
        let hub = LearnHub::default();
        hub.learn("master_level");
        hub.cancel();
        assert!(!send(&hub, control(1)).0);
        hub.learn("master_level");
        send(&hub, control(1));
        assert!(send(&hub, control(1)).0);
        hub.set_map(MidiMap::default());
        assert!(!send(&hub, control(1)).0);
    }
}
