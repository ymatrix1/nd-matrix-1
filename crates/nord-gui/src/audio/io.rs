//! CPAL audio output stream and MIDIR MIDI input listener.

use super::audio_devices::audio_devices;
use super::buffer::buffer_frames_from_args;
use super::midi_out::{midi_out_ports, midi_out_queue, run_midi_output};
use super::midi_ports::{midi_ports, pick_port, MidiChoice, MidiCtl, MidiPortsWorker};
use super::output::Output;
use super::priority::boost_current_thread;
#[cfg(test)]
use super::AudioCommand;
use super::AudioHandle;
use midir::{Ignore, MidiInput, MidiInputConnection};
use nord_core::fx_pool::FxPool;
use nord_core::midi::MidiEvent;
use nord_core::midi_clock::{MidiClockFollower, TIMING_CLOCK};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Spawns the audio output stream (CPAL) and MIDI input listener (MIDIR).
/// `saved_buffer` is the buffer size chosen in the UI; `--audio-buffer` wins over it.
pub fn start_audio_and_midi(
    active_keys: Arc<[AtomicBool; 128]>,
    saved_buffer: Option<u32>,
) -> AudioHandle {
    let (mut handle, rx) = AudioHandle::standalone();
    let (ports, ports_worker) = midi_ports();
    handle.set_midi_ports(ports);
    let (out_ports, out_worker) = midi_out_ports();
    handle.set_midi_out_ports(out_ports);
    let (midi_out, midi_messages) = midi_out_queue();
    std::thread::spawn(move || run_midi_output(out_worker, midi_messages));
    let (devices, devices_worker) = audio_devices();
    handle.set_audio_devices(devices);

    // 1. Spawn Audio Output Thread
    let audio_rx = rx;
    let control = handle.control().cloned();
    let to_audio = handle.cmd_sender.clone();
    let telemetry = handle.telemetry().cell();
    let meter = Arc::clone(handle.meter());
    let argv: Vec<String> = std::env::args().collect();
    let buffer = buffer_frames_from_args(&argv).or(saved_buffer);
    let boost = !argv.iter().any(|a| a == "--no-thread-boost");
    std::thread::spawn(move || {
        let mut output = Output::new(
            audio_rx,
            control,
            to_audio,
            telemetry,
            meter,
            buffer,
            boost,
            devices_worker,
        );
        output.midi_out = Some(midi_out);
        output.run();
    });

    // 2. Spawn MIDI In Listener
    let midi_handle = handle.clone();
    let midi_keys = Arc::clone(&active_keys);
    std::thread::spawn(move || {
        run_midi_input(midi_handle, midi_keys, ports_worker);
    });

    handle
}

/// MIDI-in thread: owns the `midir` connection, follows the GUI's port choice and rescans on
/// request (hot plug). The first scan happens here, so start-up still opens the first port.
fn run_midi_input(
    handle: AudioHandle,
    active_keys: Arc<[AtomicBool; 128]>,
    worker: MidiPortsWorker,
) {
    let mut choice = MidiChoice::First;
    let mut conn: Option<(String, MidiInputConnection<()>)> = None;
    refresh_midi(&handle, &active_keys, &worker, &choice, &mut conn);
    while let Ok(ctl) = worker.rx.recv() {
        if let MidiCtl::Select(c) = ctl {
            choice = c;
        }
        refresh_midi(&handle, &active_keys, &worker, &choice, &mut conn);
    }
}

/// Re-reads the port list, (re)connects to the port `choice` names and publishes the result.
fn refresh_midi(
    handle: &AudioHandle,
    active_keys: &Arc<[AtomicBool; 128]>,
    worker: &MidiPortsWorker,
    choice: &MidiChoice,
    conn: &mut Option<(String, MidiInputConnection<()>)>,
) {
    let mut midi_in = match MidiInput::new("ND Matrix 1 MIDI In") {
        Ok(m) => m,
        Err(e) => {
            eprintln!("[MIDI] Failed to initialize MidiInput: {}", e);
            worker.publish(
                vec![],
                choice.clone(),
                None,
                format!("MIDI unavailable: {e}"),
            );
            return;
        }
    };
    midi_in.ignore(Ignore::None);
    let ports = midi_in.ports();
    let names: Vec<String> = ports
        .iter()
        .map(|p| midi_in.port_name(p).unwrap_or_else(|_| "Unknown".into()))
        .collect();
    let want = pick_port(&names, choice);
    let want_name = want.map(|i| names[i].clone());
    if want_name.is_some() && conn.as_ref().map(|(n, _)| n) == want_name.as_ref() {
        worker.publish(names, choice.clone(), want_name, String::new());
        return;
    }
    if let Some((_, old)) = conn.take() {
        old.close();
        release_stuck_notes(handle, active_keys);
    }
    let (connected, status) = match want {
        Some(i) => {
            println!("[MIDI] Connecting to port: {}", names[i]);
            let (h, k) = (handle.clone(), Arc::clone(active_keys));
            let mut clock = MidiClockFollower::from_env();
            match midi_in.connect(
                &ports[i],
                "nd-matrix-1-input",
                move |stamp, message, _| handle_midi_input(stamp, message, &mut clock, &h, &k),
                (),
            ) {
                Ok(c) => {
                    *conn = Some((names[i].clone(), c));
                    (Some(names[i].clone()), String::new())
                }
                Err(e) => {
                    eprintln!("[MIDI] Failed to connect to port: {}", e);
                    (None, format!("Could not open the port: {e}"))
                }
            }
        }
        None if matches!(choice, MidiChoice::Off) => (None, String::new()),
        None if names.is_empty() => (None, "No MIDI input devices found".to_string()),
        None => (None, "Chosen MIDI port not found".to_string()),
    };
    worker.publish(names, choice.clone(), connected, status);
}

/// A port that goes away or is replaced must not leave notes hanging or keys lit.
fn release_stuck_notes(handle: &AudioHandle, active_keys: &[AtomicBool; 128]) {
    for k in active_keys {
        k.store(false, Ordering::Relaxed);
    }
    // Pedals first: All Notes Off does not release what a held pedal sustains.
    use nord_core::midi::cc;
    for channel in 0..16 {
        for controller in [cc::SUSTAIN_PEDAL, cc::SOSTENUTO_PEDAL, cc::ALL_NOTES_OFF] {
            handle.send_midi(MidiEvent::ControlChange {
                channel,
                controller,
                value: 0,
            });
        }
    }
}

/// One message of the input port, `stamp` in microseconds: MIDI clock sets the tempo, the rest
/// goes to [`handle_midi_bytes`].
fn handle_midi_input(
    stamp: u64,
    message: &[u8],
    clock: &mut MidiClockFollower,
    handle: &AudioHandle,
    active_keys: &[AtomicBool; 128],
) {
    if message.first() == Some(&TIMING_CLOCK) {
        if let Some(bpm) = clock.tick(stamp) {
            handle.send_clock_tempo(bpm);
        }
    } else {
        handle_midi_bytes(message, handle, active_keys);
    }
}

/// Parses raw MIDI bytes and updates the atomic key states and audio engine.
pub fn handle_midi_bytes(message: &[u8], handle: &AudioHandle, active_keys: &[AtomicBool; 128]) {
    if let Some(event) = MidiEvent::from_bytes(message) {
        // A user binding (or learn mode) takes the message before the firmware CC map sees it.
        if handle.midi_learn().on_midi(event, |cmd| {
            handle.send_command(cmd);
        }) {
            return;
        }
        match event {
            MidiEvent::NoteOn { note, velocity, .. } if (note as usize) < active_keys.len() => {
                active_keys[note as usize].store(velocity > 0, Ordering::Relaxed);
            }
            MidiEvent::NoteOff { note, .. } if (note as usize) < active_keys.len() => {
                active_keys[note as usize].store(false, Ordering::Relaxed);
            }
            MidiEvent::ControlChange { controller, .. }
                if controller == nord_core::midi::cc::ALL_NOTES_OFF
                    || controller == nord_core::midi::cc::ALL_SOUND_OFF =>
            {
                for k in active_keys {
                    k.store(false, Ordering::Relaxed);
                }
            }
            _ => {}
        }
        handle.send_midi(event);
    }
}

/// Workers for the FX racks (`NS4_FX_WORKERS`), shared by the app and `--audio-probe`.
pub(super) fn fx_pool(boost: bool) -> Option<Arc<FxPool>> {
    FxPool::from_env(if boost {
        || {
            boost_current_thread();
        }
    } else {
        || {}
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_clock_sets_the_tempo_and_notes_still_pass() {
        let (handle, rx) = AudioHandle::new();
        let keys = std::array::from_fn(|_| AtomicBool::new(false));
        let mut clock = MidiClockFollower::default();
        handle.set_midi_options(true, false);
        // 120 BPM: 24 clocks per half second
        for i in 0..25u64 {
            handle_midi_input(i * 500_000 / 24, &[0xF8], &mut clock, &handle, &keys);
        }
        let tempo = handle.take_clock_tempo().unwrap();
        assert!((tempo - 120.0).abs() < 0.05, "{tempo}");
        assert!(rx
            .try_iter()
            .all(|c| matches!(c, AudioCommand::ClockTempo(_))));
        handle_midi_input(0, &[0x90, 60, 90], &mut clock, &handle, &keys);
        assert!(keys[60].load(Ordering::Relaxed));
    }

    #[test]
    fn a_bound_cc_drives_its_control_instead_of_the_engine() {
        let (handle, rx) = AudioHandle::new();
        let keys: [AtomicBool; 128] = std::array::from_fn(|_| AtomicBool::new(false));
        handle.midi_learn().learn("piano_a_level");
        handle_midi_bytes(&[0xB0, 1, 0], &handle, &keys);
        handle_midi_bytes(&[0xB0, 1, 127], &handle, &keys);
        let sent: Vec<AudioCommand> = rx.try_iter().collect();
        assert!(
            matches!(sent[..], [AudioCommand::SetPianoLevel(v)] if v == 1.0),
            "{sent:?}"
        );
    }

    #[test]
    fn test_handle_midi_bytes_note_on_off() {
        let (handle, rx) = AudioHandle::new();
        let active_keys: Arc<[AtomicBool; 128]> =
            Arc::new(std::array::from_fn(|_| AtomicBool::new(false)));

        let note_on = [0x90, 60, 90];
        handle_midi_bytes(&note_on, &handle, &active_keys);
        assert!(active_keys[60].load(Ordering::Relaxed));

        match rx.try_recv() {
            Ok(AudioCommand::Midi(MidiEvent::NoteOn { note, velocity, .. })) => {
                assert_eq!(note, 60);
                assert_eq!(velocity, 90);
            }
            _ => panic!("Expected NoteOn event"),
        }

        let note_off = [0x90, 60, 0];
        handle_midi_bytes(&note_off, &handle, &active_keys);
        assert!(!active_keys[60].load(Ordering::Relaxed));

        match rx.try_recv() {
            Ok(AudioCommand::Midi(MidiEvent::NoteOff { note, .. })) => {
                assert_eq!(note, 60);
            }
            _ => panic!("Expected NoteOff event"),
        }
    }

    #[test]
    fn a_controller_panic_unlights_the_keys() {
        let (handle, _rx) = AudioHandle::new();
        for controller in [120, 123] {
            let keys: [AtomicBool; 128] = std::array::from_fn(|_| AtomicBool::new(false));
            handle_midi_bytes(&[0x90, 60, 90], &handle, &keys);
            handle_midi_bytes(&[0xB0, controller, 0], &handle, &keys);
            assert!(!keys[60].load(Ordering::Relaxed), "CC{controller}");
        }
    }

    #[test]
    fn release_stuck_notes_lifts_the_pedals_and_silences_every_channel() {
        use nord_core::midi::cc;
        let (handle, rx) = AudioHandle::new();
        let keys: Arc<[AtomicBool; 128]> = Arc::new(std::array::from_fn(|_| AtomicBool::new(true)));
        release_stuck_notes(&handle, &keys);
        assert!(keys.iter().all(|k| !k.load(Ordering::Relaxed)));
        let sent: Vec<(u8, u8, u8)> = std::iter::from_fn(|| rx.try_recv().ok())
            .filter_map(|c| match c {
                AudioCommand::Midi(MidiEvent::ControlChange {
                    channel,
                    controller,
                    value,
                }) => Some((channel, controller, value)),
                _ => None,
            })
            .collect();
        let want: Vec<(u8, u8, u8)> = (0..16)
            .flat_map(|ch| {
                [cc::SUSTAIN_PEDAL, cc::SOSTENUTO_PEDAL, cc::ALL_NOTES_OFF].map(|c| (ch, c, 0))
            })
            .collect();
        assert_eq!(sent, want);
    }

    #[test]
    fn the_app_and_the_probe_get_the_pool_the_setting_asks_for() {
        use nord_core::fx_pool::{workers_from_setting, ENV, ON_BY_DEFAULT};
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        let value = std::env::var(ENV).ok();
        let want = workers_from_setting(value.as_deref(), cores, ON_BY_DEFAULT);
        assert_eq!(fx_pool(false).map_or(0, |p| p.workers()), want);
    }
}
