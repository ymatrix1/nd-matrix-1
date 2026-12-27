//! `AudioHandle`: UI-side sender for audio commands and MIDI events.

use super::audio_devices::AudioDevices;
use super::control::ControlLink;
use super::meter::AudioMeter;
use super::midi_ports::MidiPorts;
use super::AudioCommand;
use crate::midi_learn::LearnHub;
use crate::telemetry::TelemetryHandle;
use crossbeam_channel::{bounded, Receiver, Sender};
use nord_core::midi::MidiEvent;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

/// Handle to communicate with the running audio background thread.
#[derive(Clone)]
pub struct AudioHandle {
    pub cmd_sender: Sender<AudioCommand>,
    /// Control-thread door (standalone only): runs the allocating program edits off the audio
    /// thread and keeps their shadow engine in step. `None`: every command goes straight to the
    /// queue (tests, headless use).
    control: Option<Arc<ControlLink>>,
    /// Lock-free engine to GUI telemetry; the audio thread publishes into it.
    pub telemetry: TelemetryHandle,
    /// Lock-free callback timing / level meter the audio thread writes (spec `gui-audio.md`).
    meter: Arc<AudioMeter>,
    /// Counts the sound edits sent (see `AudioCommand::is_program_edit`); the Program display
    /// compares it with the value at the last load / store to show the boxed `E`.
    edits: Arc<AtomicU32>,
    /// Tempo of an external MIDI clock not yet shown (`f32` bits, `0` = none).
    clock_bpm: Arc<AtomicU32>,
    /// The "follow external MIDI clock" setting, read by the MIDI input thread.
    follow_clock: Arc<AtomicBool>,
    /// The Extern arpeggiator setting last sent to the engine.
    extern_arp: Arc<AtomicBool>,
    /// MIDI learn bindings, shared with the MIDI input thread.
    midi_learn: LearnHub,
    /// MIDI input port list and selection (standalone only).
    midi_ports: Option<MidiPorts>,
    midi_out_ports: Option<MidiPorts>,
    /// Audio output device list and independent per-app selection (#739, standalone only).
    audio_devices: Option<AudioDevices>,
}

impl AudioHandle {
    pub fn new() -> (Self, Receiver<AudioCommand>) {
        Self::with_capacity(1024)
    }

    pub fn with_capacity(capacity: usize) -> (Self, Receiver<AudioCommand>) {
        let (tx, rx) = bounded(capacity);
        (
            Self {
                cmd_sender: tx,
                control: None,
                telemetry: TelemetryHandle::new(),
                meter: Arc::new(AudioMeter::default()),
                edits: Arc::new(AtomicU32::new(0)),
                clock_bpm: Arc::default(),
                follow_clock: Arc::default(),
                extern_arp: Arc::default(),
                midi_learn: LearnHub::default(),
                midi_ports: None,
                midi_out_ports: None,
                audio_devices: None,
            },
            rx,
        )
    }

    /// Handle of the real standalone: allocating program edits go through the control thread
    /// (`audio::control`) until the audio thread attaches the shadow engine.
    pub fn standalone() -> (Self, Receiver<AudioCommand>) {
        let (mut handle, rx) = Self::new();
        handle.control = Some(Arc::new(ControlLink::new()));
        (handle, rx)
    }

    /// The audio callback meter (late blocks, worst block time, output peak).
    pub fn meter(&self) -> &Arc<AudioMeter> {
        &self.meter
    }

    /// Replaces the meter with one another thread writes (the plugin's `process()`).
    pub fn set_meter(&mut self, meter: Arc<AudioMeter>) {
        self.meter = meter;
    }

    /// The MIDI learn bindings.
    pub fn midi_learn(&self) -> &LearnHub {
        &self.midi_learn
    }

    /// Attaches the MIDI output port list (standalone only).
    pub fn set_midi_out_ports(&mut self, ports: MidiPorts) {
        self.midi_out_ports = Some(ports);
    }

    /// The MIDI output ports; `None` in the plugin, whose host owns the output.
    pub fn midi_out_ports(&self) -> Option<&MidiPorts> {
        self.midi_out_ports.as_ref()
    }

    /// Shares bindings owned elsewhere (the plugin keeps them with its state).
    pub fn set_midi_learn(&mut self, hub: LearnHub) {
        self.midi_learn = hub;
    }

    /// Attaches the MIDI input port list (the standalone start-up does this once).
    pub fn set_midi_ports(&mut self, ports: MidiPorts) {
        self.midi_ports = Some(ports);
    }

    /// The MIDI input port list, when this handle has one.
    pub fn midi_ports(&self) -> Option<&MidiPorts> {
        self.midi_ports.as_ref()
    }

    /// Attaches the audio output device list (standalone start-up, #739).
    pub fn set_audio_devices(&mut self, devices: AudioDevices) {
        self.audio_devices = Some(devices);
    }

    /// The audio output device list, when this handle has one (#739).
    pub fn audio_devices(&self) -> Option<&AudioDevices> {
        self.audio_devices.as_ref()
    }

    /// The control link, when this handle has one.
    pub fn control(&self) -> Option<&Arc<ControlLink>> {
        self.control.as_ref()
    }

    /// Dispatches a MIDI event arriving from outside (a MIDI input port) to the audio thread.
    /// It plays the sound engines regardless of Local Control (MIDI In always sounds).
    ///
    /// For non-critical events (e.g. continuous ModWheel, CC, NoteOn), if the event queue is full,
    /// the event is dropped to prevent unbounded latency. For critical note lifecycle events
    /// (`NoteOff`, `AllNotesOff`, `SustainPedal(0)`), this retries with a short timeout
    /// to ensure key releases are not silently dropped.
    pub fn send_midi(&self, event: MidiEvent) -> bool {
        self.enqueue_midi(event, false)
    }

    /// Dispatches an event from the instrument's own keyboard or panel (the on-screen keybed,
    /// mod wheel, pitch stick). The audio thread runs it through `handle_keyboard_midi`, the
    /// Local Control gate: with Local Control Off it is only transmitted, never played
    /// (manual p.61). Same queue policy as [`Self::send_midi`].
    pub fn send_keyboard_midi(&self, event: MidiEvent) -> bool {
        self.enqueue_midi(event, true)
    }

    fn enqueue_midi(&self, event: MidiEvent, keyboard: bool) -> bool {
        let is_critical = match event {
            MidiEvent::NoteOff { .. } => true,
            MidiEvent::ControlChange {
                controller, value, ..
            } => {
                controller == nord_core::midi::cc::ALL_NOTES_OFF
                    || controller == nord_core::midi::cc::ALL_SOUND_OFF
                    || (controller == nord_core::midi::cc::SUSTAIN_PEDAL && value == 0)
            }
            _ => false,
        };
        let cmd = if keyboard {
            AudioCommand::Keyboard(event)
        } else {
            AudioCommand::Midi(event)
        };
        if let Some(link) = &self.control {
            if keyboard {
                link.observe_keyboard_midi(event);
            } else {
                link.observe_midi(event);
            }
        }
        match self.cmd_sender.try_send(cmd) {
            Ok(()) => true,
            Err(crossbeam_channel::TrySendError::Full(returned_cmd)) => {
                if is_critical {
                    self.cmd_sender
                        .send_timeout(returned_cmd, std::time::Duration::from_millis(25))
                        .is_ok()
                } else {
                    false
                }
            }
            Err(_) => false,
        }
    }

    /// Applies the two opt-in MIDI settings (both off by default, D1573). Cheap to call every
    /// frame: the engine gets a command only when the Extern arpeggiator setting changed.
    pub fn set_midi_options(&self, follow_clock: bool, extern_arp: bool) {
        self.follow_clock.store(follow_clock, Ordering::Relaxed);
        if self.extern_arp.load(Ordering::Relaxed) != extern_arp
            && self.send_command(AudioCommand::ExternArp(extern_arp))
        {
            self.extern_arp.store(extern_arp, Ordering::Relaxed);
        }
    }

    /// With the setting on, an external MIDI clock overrides the Master Clock (manual p.39-40):
    /// sends its tempo to the engine and keeps it for the CLK pill.
    pub fn send_clock_tempo(&self, bpm: f32) -> bool {
        if !self.follow_clock.load(Ordering::Relaxed) {
            return false;
        }
        self.clock_bpm.store(bpm.to_bits(), Ordering::Relaxed);
        self.send_command(AudioCommand::ClockTempo(bpm))
    }

    /// The latest external clock tempo not yet shown.
    pub fn take_clock_tempo(&self) -> Option<f32> {
        let bits = self.clock_bpm.swap(0, Ordering::Relaxed);
        (bits != 0).then(|| f32::from_bits(bits))
    }

    pub fn send_command(&self, cmd: AudioCommand) -> bool {
        if cmd.is_program_edit() {
            self.edits.fetch_add(1, Ordering::Relaxed);
        }
        match &self.control {
            Some(link) => link.send(cmd, &self.cmd_sender),
            None => self.cmd_sender.try_send(cmd).is_ok(),
        }
    }

    /// Number of sound edits sent so far (wraps).
    pub fn edit_count(&self) -> u32 {
        self.edits.load(Ordering::Relaxed)
    }

    /// The telemetry reader the panel polls once per frame.
    pub fn telemetry(&self) -> &TelemetryHandle {
        &self.telemetry
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_sound_edits_move_the_edit_count_and_clones_share_it() {
        let (handle, _rx) = AudioHandle::new();
        let copy = handle.clone();
        handle.send_command(AudioCommand::SetMasterVolume(0.3));
        assert_eq!(copy.edit_count(), 0);
        handle.send_command(AudioCommand::SetSynthCutoff(0.3));
        assert_eq!(copy.edit_count(), 1);
    }

    #[test]
    fn an_external_clock_tempo_reaches_the_engine_and_the_pill_once() {
        let (handle, rx) = AudioHandle::new();
        assert_eq!(handle.take_clock_tempo(), None);
        assert!(!handle.send_clock_tempo(99.0), "off by default");
        assert!(rx.try_recv().is_err());
        handle.set_midi_options(true, false);
        assert!(rx.try_recv().is_err(), "nothing changed in the engine");
        handle.send_clock_tempo(132.0);
        assert_eq!(handle.edit_count(), 0, "not a program edit");
        assert!(matches!(rx.try_recv(), Ok(AudioCommand::ClockTempo(b)) if b == 132.0));
        assert_eq!(handle.take_clock_tempo(), Some(132.0));
        assert_eq!(handle.take_clock_tempo(), None);
    }

    #[test]
    fn the_extern_arp_setting_is_sent_once_per_change() {
        let (handle, rx) = AudioHandle::new();
        handle.set_midi_options(false, true);
        handle.set_midi_options(false, true);
        let sent: Vec<_> = rx.try_iter().collect();
        assert!(matches!(sent[..], [AudioCommand::ExternArp(true)]));
    }

    #[test]
    fn handles_share_one_telemetry_cell() {
        let (handle, _rx) = AudioHandle::new();
        let copy = handle.clone();
        let mut e = nord_core::engine::Stage4Engine::new(48_000.0);
        e.attach_telemetry(handle.telemetry().cell());
        e.publish_telemetry();
        assert!(copy.telemetry().latest().get().is_some());
    }

    #[test]
    fn keyboard_and_midi_in_use_different_commands() {
        let (handle, rx) = AudioHandle::new();
        let ev = MidiEvent::NoteOn {
            channel: 0,
            note: 61,
            velocity: 80,
        };
        assert!(handle.send_keyboard_midi(ev));
        assert!(handle.send_midi(ev));
        assert!(matches!(rx.try_recv(), Ok(AudioCommand::Keyboard(e)) if e == ev));
        assert!(matches!(rx.try_recv(), Ok(AudioCommand::Midi(e)) if e == ev));
    }

    #[test]
    fn test_audio_handle_channel() {
        let (handle, rx) = AudioHandle::new();
        handle.send_midi(MidiEvent::NoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
        });
        match rx.try_recv() {
            Ok(AudioCommand::Midi(MidiEvent::NoteOn { note, velocity, .. })) => {
                assert_eq!(note, 60);
                assert_eq!(velocity, 100);
            }
            _ => panic!("Expected NoteOn"),
        }
    }

    #[test]
    fn test_midi_queue_overflow_policy() {
        let (handle, rx) = AudioHandle::with_capacity(2);

        let mod_wheel = MidiEvent::ControlChange {
            channel: 0,
            controller: nord_core::midi::cc::MOD_WHEEL,
            value: 64,
        };

        // Fill queue to capacity with non-critical events
        assert!(handle.send_midi(mod_wheel));
        assert!(handle.send_midi(mod_wheel));

        // Non-critical event drops immediately when full
        assert!(!handle.send_midi(mod_wheel));

        // Spawn a background consumer synchronized before the 25 ms send_timeout window
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let barrier_bg = std::sync::Arc::clone(&barrier);
        let drain_thread = std::thread::spawn(move || {
            barrier_bg.wait();
            std::thread::sleep(std::time::Duration::from_millis(2));
            let _ = rx.recv();
            let _ = rx.recv();
            rx
        });

        // Critical lifecycle event (NoteOff) waits for drainage and succeeds!
        barrier.wait();
        let note_off = MidiEvent::NoteOff {
            channel: 0,
            note: 60,
            velocity: 0,
        };
        assert!(handle.send_midi(note_off));

        let _rx = drain_thread.join().unwrap();
    }
}
