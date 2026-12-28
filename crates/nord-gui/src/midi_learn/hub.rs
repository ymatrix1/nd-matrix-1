//! The state shared by the MIDI input thread and the UI. Both are control threads, so a `Mutex`
//! is allowed; the audio thread never sees it.

use super::link::{link, AudioLink, ControlLink};
use super::targets::{resolve, TARGETS};
use crate::audio::AudioCommand;
use crate::modern_ui::ModernUiState;
use crate::panel::Stage4PanelState;
use nord_core::midi::MidiEvent;
use nord_core::midi_learn::{capture, Binding, BindingTable, MidiMap};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

struct Inner {
    map: MidiMap,
    table: BindingTable,
    /// Control waiting for a physical control to be moved.
    learning: Option<&'static str>,
    /// Latest position per target the UI has not shown yet.
    pending: [Option<f32>; TARGETS.len()],
    /// Woken when there is something new to show.
    ui: Option<egui::Context>,
    /// A plugin's audio thread.
    audio: Option<ControlLink>,
}

// Written out: arrays past 32 entries have no `Default`.
impl Default for Inner {
    fn default() -> Self {
        Self {
            map: MidiMap::default(),
            table: BindingTable::default(),
            learning: None,
            pending: [None; TARGETS.len()],
            ui: None,
            audio: None,
        }
    }
}

impl Inner {
    fn recompile(&mut self) {
        self.table = self.map.compile(resolve);
        if let Some(audio) = &self.audio {
            audio.publish(self.table);
        }
    }

    fn set_learning(&mut self, target: Option<&'static str>) {
        self.learning = target;
        if let Some(audio) = &self.audio {
            while audio.captured.try_recv().is_ok() {}
            audio.learning.store(target.is_some(), Ordering::Relaxed);
        }
    }

    fn bind_captured(&mut self, event: MidiEvent) -> bool {
        let (Some(target), Some(source)) = (self.learning, capture(event)) else {
            return false;
        };
        // A full map keeps waiting, so the user sees that nothing was bound.
        if self.map.bind(Binding::new(source, target)).is_ok() {
            self.set_learning(None);
            self.recompile();
            self.wake();
        } else {
            self.set_learning(Some(target));
        }
        true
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

    /// Connects a host whose MIDI arrives on the audio thread. A later call replaces the link.
    pub fn connect(&self) -> AudioLink {
        let (control, audio) = link();
        let mut inner = self.lock();
        inner.audio = Some(control);
        inner.recompile();
        audio
    }

    /// Whether a host applies the bindings itself ([`Self::connect`]).
    pub fn is_connected(&self) -> bool {
        self.lock().audio.is_some()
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

    /// Changes the bindings in place, so a binding learned meanwhile is not lost.
    pub fn edit(&self, change: impl FnOnce(&mut MidiMap)) {
        let mut inner = self.lock();
        change(&mut inner.map);
        inner.recompile();
    }

    /// Binds the next controller movement to control `id`; `false` when it cannot be bound.
    pub fn learn(&self, id: &str) -> bool {
        let target = resolve(id).map(|i| TARGETS[usize::from(i)].id);
        self.lock().set_learning(target);
        target.is_some()
    }

    pub fn cancel(&self) {
        self.lock().set_learning(None);
    }

    /// The control waiting to be bound.
    pub fn learning(&self) -> Option<&'static str> {
        self.lock().learning
    }

    /// One message from the controller. `true` when learn mode or a binding took it, so the
    /// engine must not see it; `send` gets the commands of the bound controls.
    pub fn on_midi(&self, event: MidiEvent, mut send: impl FnMut(AudioCommand)) -> bool {
        let mut inner = self.lock();
        if inner.bind_captured(event) {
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
    pub fn show(
        &self,
        ui: &egui::Context,
        state: &mut Stage4PanelState,
        modern: &mut ModernUiState,
    ) {
        let mut inner = self.lock();
        // A plugin's editor window gets a new context every time it opens.
        inner.ui = Some(ui.clone());
        let captured = inner
            .audio
            .as_ref()
            .and_then(|a| a.captured.try_recv().ok());
        if let Some(event) = captured {
            inner.bind_captured(event);
        }
        // Nothing wakes the UI from the audio thread.
        if inner.audio.is_some() && inner.learning.is_some() {
            ui.request_repaint_after(Duration::from_millis(30));
        }
        for (target, pending) in TARGETS.iter().zip(&mut inner.pending) {
            if let Some(position) = pending.take() {
                (target.show)(state, modern, position);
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
        hub.show(
            &egui::Context::default(),
            &mut state,
            &mut ModernUiState::new(true),
        );
        assert_eq!(state.organ_a_level, 1.0);
    }

    #[test]
    fn a_connected_host_learns_on_the_audio_thread_and_binds_on_the_next_frame() {
        let hub = LearnHub::default();
        let mut audio = hub.connect();
        assert!(hub.is_connected());
        hub.learn("synth_a_level");
        assert!(audio.on_midi(control(5), |_, _| {}));
        hub.show(
            &egui::Context::default(),
            &mut Stage4PanelState::default(),
            &mut ModernUiState::new(true),
        );
        assert_eq!(hub.learning(), None);
        let mut sets = Vec::new();
        assert!(audio.on_midi(control(127), |t, v| sets.push((t, v))));
        assert_eq!(sets, vec![(resolve("synth_a_level").unwrap(), 1.0)]);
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
