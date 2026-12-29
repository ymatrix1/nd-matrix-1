//! `ControlLink`: the shared door between every sending thread and the [`ProgramControl`].
//!
//! The UI thread and the MIDI thread both send through the `AudioHandle`; the link serialises them
//! onto the shadow engine with a `Mutex`. Both are control threads, so the lock is allowed here (it
//! is never taken on the audio thread). Until the audio thread has opened the output device and
//! knows its sample rate, the link only records (`Waiting`); `attach` builds the shadow, replays
//! the record in order and goes `Active`. A later `attach` (another output device, so a new engine)
//! sends the last firmware switches again.

use super::{EngineMenus, ProgramControl};
use crate::audio::{AudioCommand, ProgramEdit};
use crossbeam_channel::{Receiver, Sender};
use nord_core::midi::MidiEvent;
use nord_core::morph::LayerId;
use nord_core::render_opts::FirmwareOptions;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Commands recorded before the shadow exists (a start-up burst; a device-less session stops
/// recording at the cap instead of growing without bound).
const BACKLOG_CAP: usize = 8192;

enum State {
    Waiting(Vec<AudioCommand>),
    Active(Box<ProgramControl>),
}

/// Shared handle onto the control thread's state.
pub struct ControlLink {
    state: Mutex<State>,
    /// The last `SetFirmwareOptions` sent; only read or written while `state` is held.
    firmware: Mutex<Option<FirmwareOptions>>,
    /// The last Extern arpeggiator setting sent (`AudioCommand::ExternArp`).
    extern_arp: AtomicBool,
    /// The last SOLO monitor the audio queue took (`ProgramEdit::LayerMonitor`).
    layer_monitor: Mutex<Option<LayerId>>,
}

impl Default for ControlLink {
    fn default() -> Self {
        Self::new()
    }
}

impl ControlLink {
    /// A link that records until [`Self::attach`].
    pub fn new() -> Self {
        Self {
            state: Mutex::new(State::Waiting(Vec::new())),
            firmware: Mutex::new(None),
            extern_arp: AtomicBool::new(false),
            layer_monitor: Mutex::new(None),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn firmware(&self) -> MutexGuard<'_, Option<FirmwareOptions>> {
        self.firmware.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The per-program menu settings of the shadow engine, which follows program loads, recalls,
    /// Undo, Redo and Paste; `None` until the audio thread attached.
    pub fn engine_menus(&self) -> Option<EngineMenus> {
        match &*self.lock() {
            State::Active(control) => Some(EngineMenus::of(control.shadow())),
            State::Waiting(_) => None,
        }
    }

    /// The Extern arpeggiator setting a newly built engine has to take over: the `AudioHandle`
    /// sends it only when it changes.
    pub fn extern_arp(&self) -> bool {
        self.extern_arp.load(Ordering::Relaxed)
    }

    /// The SOLO monitor a newly built engine has to take over: the UI sends it only when it
    /// changes.
    pub fn layer_monitor(&self) -> Option<LayerId> {
        *self
            .layer_monitor
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Called by the audio thread once the sample rate is known, before the stream starts. A second
    /// call (the output device changed) returns the last firmware switches, opt-outs included, so
    /// the new engine does not fall back to its own defaults. The caller applies them to that engine
    /// before its stream starts: nothing goes through the command queue, so a full queue cannot lose
    /// them. Commands still waiting in `queued` (the old stream stopped draining) may hold older
    /// switches, so their count is returned too: the new callback applies the switches again after
    /// that many commands (`AudioCallback::with_restore`). The queue is not touched, so no
    /// producer can be overtaken. The rest of the panel state is not restored.
    #[must_use]
    pub fn attach(
        &self,
        sample_rate: f32,
        to_audio: Sender<AudioCommand>,
        queued: &Receiver<AudioCommand>,
    ) -> Option<(FirmwareOptions, usize)> {
        let mut control = Box::new(ProgramControl::new(sample_rate, to_audio));
        let mut state = self.lock();
        let replay = match &mut *state {
            State::Waiting(backlog) => {
                for cmd in std::mem::take(backlog) {
                    // Plain commands already reached the audio queue; control operations did not.
                    control.dispatch(cmd);
                }
                None
            }
            State::Active(_) => {
                control.dispatch(AudioCommand::ExternArp(self.extern_arp()));
                let last = *self.firmware();
                if let Some(opts) = last {
                    // The shadow only: the caller applies the same switches to the new engine.
                    control.dispatch(AudioCommand::SetFirmwareOptions(opts));
                }
                // Counted under the lock: no newer switch command can be among them.
                last.map(|opts| (opts, queued.len()))
            }
        };
        *state = State::Active(control);
        replay
    }

    /// `true` once the shadow engine runs.
    pub fn is_active(&self) -> bool {
        matches!(&*self.lock(), State::Active(_))
    }

    /// Sends `cmd`: control operations are executed here, everything else is mirrored onto the
    /// shadow and forwarded to the audio queue.
    pub fn send(&self, cmd: AudioCommand, to_audio: &Sender<AudioCommand>) -> bool {
        let mut state = self.lock();
        if let AudioCommand::ExternArp(on) = cmd {
            self.extern_arp.store(on, Ordering::Relaxed);
        }
        if let AudioCommand::SetFirmwareOptions(opts) = &cmd {
            *self.firmware() = Some(*opts);
        }
        let monitor = match &cmd {
            AudioCommand::Program(ProgramEdit::LayerMonitor(layer)) => Some(*layer),
            _ => None,
        };
        let sent = match &mut *state {
            State::Active(control) => match control.dispatch(cmd) {
                Some(forward) => to_audio.try_send(forward).is_ok(),
                None => true,
            },
            State::Waiting(backlog) => {
                let deferred = matches!(&cmd, AudioCommand::Program(e) if e.is_control_op());
                if backlog.len() < BACKLOG_CAP {
                    backlog.push(cmd.clone());
                }
                deferred || to_audio.try_send(cmd).is_ok()
            }
        };
        // A refused command is sent again by the UI: only what was taken counts.
        if let (true, Some(layer)) = (sent, monitor) {
            *self
                .layer_monitor
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = layer;
        }
        sent
    }

    /// Mirrors a MIDI event onto the shadow (called by `AudioHandle::send_midi`).
    pub fn observe_midi(&self, event: MidiEvent) {
        self.observe_cmd(event, AudioCommand::Midi(event));
    }

    /// Mirrors an on-screen keyboard / wheel event (`AudioHandle::send_keyboard_midi`); the shadow
    /// applies it through the same Local Control gate as the live engine.
    pub fn observe_keyboard_midi(&self, event: MidiEvent) {
        self.observe_cmd(event, AudioCommand::Keyboard(event));
    }

    fn observe_cmd(&self, event: MidiEvent, cmd: AudioCommand) {
        if matches!(event, MidiEvent::NoteOn { .. } | MidiEvent::NoteOff { .. }) {
            return;
        }
        let mut state = self.lock();
        match &mut *state {
            State::Active(control) => control.observe(&cmd),
            State::Waiting(backlog) if backlog.len() < BACKLOG_CAP => backlog.push(cmd),
            State::Waiting(_) => {}
        }
    }

    /// Undo / Redo the control thread currently holds.
    pub fn undo_status(
        &self,
    ) -> (
        Option<nord_core::engine::UndoOp>,
        Option<nord_core::engine::UndoOp>,
    ) {
        match &*self.lock() {
            State::Active(c) => c.undo_status(),
            State::Waiting(_) => (None, None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_link_waits_and_reports_nothing_to_undo() {
        let link = ControlLink::default();
        assert!(!link.is_active());
        assert_eq!(link.undo_status(), (None, None));
    }

    #[test]
    fn only_a_solo_monitor_the_queue_took_is_kept_for_a_new_engine() {
        let link = ControlLink::new();
        let (tx, _rx) = crossbeam_channel::bounded(1);
        let solo = |layer| AudioCommand::Program(ProgramEdit::LayerMonitor(layer));
        assert!(link.send(solo(Some(LayerId::PianoB)), &tx));
        assert!(!link.send(solo(None), &tx), "the queue is full");
        assert_eq!(link.layer_monitor(), Some(LayerId::PianoB));
    }

    #[test]
    fn a_new_output_device_gets_the_firmware_switches_even_with_a_full_queue() {
        let link = ControlLink::new();
        let (tx, rx) = crossbeam_channel::bounded(1);
        assert_eq!(link.attach(48_000.0, tx.clone(), &rx), None);
        let opts = FirmwareOptions::legacy_all();
        assert!(link.send(AudioCommand::SetFirmwareOptions(opts), &tx));
        assert!(tx.is_full(), "the old stream stopped draining");

        assert_eq!(link.attach(44_100.0, tx, &rx), Some((opts, 1)));
        assert_eq!(rx.try_iter().count(), 1, "the queue is left alone");
    }

    #[test]
    fn the_first_attach_does_not_send_the_switches_twice() {
        let link = ControlLink::new();
        let (tx, rx) = crossbeam_channel::unbounded();
        let opts = FirmwareOptions::legacy_all();
        assert!(link.send(AudioCommand::SetFirmwareOptions(opts), &tx));
        assert_eq!(link.attach(48_000.0, tx, &rx), None);
        assert_eq!(rx.try_iter().count(), 1);
    }

    #[test]
    fn note_events_are_not_recorded_but_controllers_are() {
        let link = ControlLink::new();
        link.observe_midi(MidiEvent::NoteOn {
            channel: 0,
            note: 60,
            velocity: 90,
        });
        link.observe_midi(MidiEvent::PitchBend {
            channel: 0,
            value: 9000,
        });
        let guard = link.lock();
        let State::Waiting(b) = &*guard else {
            panic!("never attached");
        };
        assert_eq!(b.len(), 1);
    }
}
