//! The door between a [`super::LearnHub`] and a host that applies bindings on its audio thread
//! (the plugin). Both queues are bounded array queues built once, so [`AudioLink`] neither
//! allocates nor locks.

use crossbeam_channel::{bounded, Receiver, Sender};
use nord_core::midi::MidiEvent;
use nord_core::midi_learn::{capture, BindingTable};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Tables in flight. The audio thread only wants the newest, so the oldest is dropped when full.
const TABLES: usize = 2;

/// The control side, owned by the hub.
pub(super) struct ControlLink {
    tables: Sender<BindingTable>,
    drop_oldest: Receiver<BindingTable>,
    pub(super) learning: Arc<AtomicBool>,
    pub(super) captured: Receiver<MidiEvent>,
}

impl ControlLink {
    pub(super) fn publish(&self, table: BindingTable) {
        if let Err(full) = self.tables.try_send(table) {
            let _ = self.drop_oldest.try_recv();
            let _ = self.tables.try_send(full.into_inner());
        }
    }
}

/// The audio thread's side.
pub struct AudioLink {
    tables: Receiver<BindingTable>,
    table: BindingTable,
    learning: Arc<AtomicBool>,
    captured: Sender<MidiEvent>,
}

impl AudioLink {
    /// One message. `true` when learn mode or a binding took it; `set(target, position)` runs
    /// for each bound control.
    pub fn on_midi(&mut self, event: MidiEvent, set: impl FnMut(u16, f32)) -> bool {
        while let Ok(table) = self.tables.try_recv() {
            self.table = table;
        }
        // One message per Learn: with no editor to take it, the controller must keep playing.
        if capture(event).is_some() && self.learning.swap(false, Ordering::Relaxed) {
            let _ = self.captured.try_send(event);
            return true;
        }
        self.table.apply(event, set)
    }
}

pub(super) fn link() -> (ControlLink, AudioLink) {
    let (tables_tx, tables_rx) = bounded(TABLES);
    let (captured_tx, captured_rx) = bounded(1);
    let learning = Arc::new(AtomicBool::new(false));
    let control = ControlLink {
        tables: tables_tx,
        drop_oldest: tables_rx.clone(),
        learning: Arc::clone(&learning),
        captured: captured_rx,
    };
    let audio = AudioLink {
        tables: tables_rx,
        table: BindingTable::default(),
        learning,
        captured: captured_tx,
    };
    (control, audio)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::midi_learn::{Binding, MidiMap, Source};

    fn control() -> MidiEvent {
        MidiEvent::ControlChange {
            channel: 0,
            controller: 20,
            value: 127,
        }
    }

    #[test]
    fn the_newest_table_wins_and_learn_takes_one_message() {
        let (control_side, mut audio) = link();
        let mut map = MidiMap::default();
        let source = Source::Cc {
            channel: None,
            controller: 20,
        };
        for id in ["1", "2", "3"] {
            map.clear();
            map.bind(Binding::new(source, id)).unwrap();
            control_side.publish(map.compile(|id| id.parse().ok()));
        }
        let mut sets = Vec::new();
        assert!(audio.on_midi(control(), |t, v| sets.push((t, v))));
        assert_eq!(sets, vec![(3, 1.0)]);

        control_side.learning.store(true, Ordering::Relaxed);
        sets.clear();
        assert!(audio.on_midi(control(), |t, v| sets.push((t, v))));
        assert!(sets.is_empty(), "captured, not applied");
        assert_eq!(control_side.captured.try_recv(), Ok(control()));
        audio.on_midi(control(), |t, v| sets.push((t, v)));
        assert_eq!(sets, vec![(3, 1.0)]);
    }
}
