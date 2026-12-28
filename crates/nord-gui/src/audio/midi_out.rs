//! MIDI output of the standalone app: what the engine queues (Extern layers, keyboard transmit,
//! Program Change) goes to the port chosen in Settings.
//!
//! The audio callback drains the engine into a bounded channel (`try_send`, no allocation, no
//! lock); the MIDI-out thread here owns the `midir` connection. No port is opened until one is
//! chosen, so nothing leaves the app by default.

use super::audio_devices::selected_row;
use super::midi_ports::{midi_ports, pick_port, MidiChoice, MidiCtl, MidiPorts, MidiPortsWorker};
use crossbeam_channel::{bounded, select, Receiver, Sender};
use midir::{MidiOutput, MidiOutputConnection};
use nord_core::engine::{MidiOut, Stage4Engine, MIDI_OUT_CAPACITY};
use nord_core::midi::cc;

/// The audio side and the thread side of the outgoing queue. Sized like the engine's own queue,
/// so one full engine drain fits.
pub fn midi_out_queue() -> (Sender<MidiOut>, Receiver<MidiOut>) {
    bounded(MIDI_OUT_CAPACITY)
}

/// The output port list: like the input one, but `Off` until a port is picked.
pub fn midi_out_ports() -> (MidiPorts, MidiPortsWorker) {
    let (ports, worker) = midi_ports();
    worker.publish(Vec::new(), MidiChoice::Off, None, String::new());
    (ports, worker)
}

/// Audio thread: moves the engine's queued messages to `tx`. A full channel drops the message.
pub fn forward_midi_out(engine: &mut Stage4Engine, tx: &Sender<MidiOut>) {
    while let Some(message) = engine.pop_midi_out() {
        let _ = tx.try_send(message);
    }
}

/// Lifts the pedals and releases every note on all channels of a port that is being left.
fn silence(mut send: impl FnMut(&[u8])) {
    for channel in 0..16 {
        for controller in [cc::SUSTAIN_PEDAL, cc::SOSTENUTO_PEDAL, cc::ALL_NOTES_OFF] {
            send(&[0xB0 | channel, controller, 0]);
        }
    }
}

type Connection = Option<(String, MidiOutputConnection)>;

/// MIDI-out thread: follows the GUI's port choice and writes the queued messages.
pub fn run_midi_output(worker: MidiPortsWorker, messages: Receiver<MidiOut>) {
    let mut choice = MidiChoice::Off;
    let mut conn: Connection = None;
    refresh(&worker, &choice, &mut conn);
    loop {
        select! {
            recv(worker.rx) -> ctl => {
                let Ok(ctl) = ctl else { break };
                if let MidiCtl::Select(c) = ctl {
                    choice = c;
                }
                refresh(&worker, &choice, &mut conn);
            }
            recv(messages) -> message => {
                let Ok(message) = message else { break };
                if let Some((_, port)) = &mut conn {
                    let bytes = message.bytes();
                    if let Err(e) = port.send(&bytes[..usize::from(message.len.min(3))]) {
                        eprintln!("[MIDI] Send failed: {e}");
                    }
                }
            }
        }
    }
}

/// Silences and closes the open port.
fn close(conn: &mut Connection) {
    if let Some((_, mut port)) = conn.take() {
        silence(|bytes| {
            let _ = port.send(bytes);
        });
        port.close();
    }
}

/// Re-reads the port list, (re)connects to the port `choice` names and publishes the result.
fn refresh(worker: &MidiPortsWorker, choice: &MidiChoice, conn: &mut Connection) {
    let midi_out = match MidiOutput::new("ND Matrix 1 MIDI Out") {
        Ok(m) => m,
        Err(e) => {
            let status = format!("MIDI unavailable: {e}");
            worker.publish(vec![], choice.clone(), None, status);
            return;
        }
    };
    let ports = midi_out.ports();
    let names: Vec<String> = ports
        .iter()
        .map(|p| midi_out.port_name(p).unwrap_or_else(|_| "Unknown".into()))
        .collect();
    let want = pick_port(&names, choice);
    let want_name = want.map(|i| names[i].clone());
    if want_name.is_some() && conn.as_ref().map(|(n, _)| n) == want_name.as_ref() {
        worker.publish(names, choice.clone(), want_name, String::new());
        return;
    }
    close(conn);
    let (connected, status) = match want {
        Some(i) => match midi_out.connect(&ports[i], "nd-matrix-1-output") {
            Ok(port) => {
                *conn = Some((names[i].clone(), port));
                (Some(names[i].clone()), String::new())
            }
            Err(e) => (None, format!("Could not open the port: {e}")),
        },
        None if matches!(choice, MidiChoice::Off) => (None, String::new()),
        None => (None, "Chosen MIDI port not found".to_string()),
    };
    worker.publish(names, choice.clone(), connected, status);
}

/// "MIDI output" control group: port dropdown (`Off` first), Rescan and status line.
pub fn show(ui: &mut egui::Ui, ports: &MidiPorts) {
    let v = ports.snapshot();
    let mut labels = vec!["Off".to_string()];
    labels.extend(v.names.iter().cloned());
    let wanted = match &v.choice {
        MidiChoice::Port(name) => Some(name.as_str()),
        _ => None,
    };
    let mut row = selected_row(&mut labels, &v.names, wanted);
    let options: Vec<(&str, usize)> = labels
        .iter()
        .enumerate()
        .map(|(i, s)| (s.as_str(), i))
        .collect();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let width = (ui.available_width() - 88.0).clamp(180.0, 340.0);
        if crate::modern_ui::widgets::modern_select(
            ui,
            "ns4_midi_out_port",
            &mut row,
            &options,
            width,
            crate::modern_ui::theme::accent_piano(),
        ) {
            match row.checked_sub(1).and_then(|i| v.names.get(i)) {
                Some(name) => ports.select(MidiChoice::Port(name.clone())),
                None => ports.select(MidiChoice::Off),
            }
        }
        let hover = "Look for MIDI outputs plugged in after the start";
        if super::midi_ports::rescan_button(ui, hover).clicked() {
            ports.rescan();
        }
    });
    if !v.status.is_empty() {
        ui.label(
            egui::RichText::new(&v.status)
                .size(9.5)
                .color(crate::modern_ui::theme::text_muted()),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::midi::MidiEvent;

    #[test]
    fn no_port_is_chosen_at_start() {
        let (ports, _worker) = midi_out_ports();
        assert_eq!(ports.snapshot().choice, MidiChoice::Off);
        assert_eq!(
            pick_port(&["A".to_string()], &ports.snapshot().choice),
            None
        );
    }

    #[test]
    fn extern_notes_reach_the_queue() {
        let mut engine = Stage4Engine::new(48_000.0);
        engine.set_layer_extern(0, true);
        engine.handle_midi(MidiEvent::NoteOn {
            channel: 0,
            note: 60,
            velocity: 90,
        });
        let (tx, rx) = midi_out_queue();
        forward_midi_out(&mut engine, &tx);
        assert_eq!(rx.try_recv(), Ok(MidiOut::note_on(12, 60, 90)));
        assert!(engine.pop_midi_out().is_none());
    }

    #[test]
    fn leaving_a_port_releases_every_channel() {
        let mut sent = Vec::new();
        silence(|b| sent.push(b.to_vec()));
        assert_eq!(sent.len(), 48);
        assert_eq!(sent[0], [0xB0, 64, 0]);
        assert_eq!(sent[47], [0xBF, 123, 0]);
    }

    #[test]
    fn the_card_renders_with_and_without_ports() {
        let (ports, worker) = midi_out_ports();
        let ctx = egui::Context::default();
        for names in [vec![], vec!["Synth".to_string()]] {
            worker.publish(names, MidiChoice::Off, None, "status".into());
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| show(ui, &ports));
            });
        }
    }
}
