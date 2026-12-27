//! Actions of the shell: panic, tap tempo and the program stepper.

use crate::audio::{AudioCommand, AudioHandle, ProgramEdit};
use crate::library::BackupLibraryState;
use crate::modern_ui::{footer, ModernUiState};
use crate::panel::Stage4PanelState;
use nord_core::midi::MidiEvent;

/// Panic (manual p.40): releases what the UI holds and silences the engine. The engine command
/// works with Local Control Off too, where the keyboard's CC 123 only goes out over MIDI.
pub(super) fn panic(state: &mut Stage4PanelState, audio: &AudioHandle) {
    let mut out = Vec::new();
    state.computer_kb.release_all(&mut out);
    out.push(MidiEvent::ControlChange {
        channel: 0,
        controller: nord_core::midi::cc::ALL_NOTES_OFF,
        value: 0,
    });
    for ev in out {
        audio.send_keyboard_midi(ev);
    }
    state.mouse_held_note = None;
    state.pitch_stick = 0.0;
    // the engine's Panic keeps the bend, so centre it as the stick shows
    footer::send_pitch_bend(audio, 0.0);
    audio.send_command(AudioCommand::Program(ProgramEdit::Panic));
}

/// TAP on the Master Clock pill: the Program bay's tap tempo (`ClockUi::tap`, manual p.40: at
/// least four taps), sent as `ProgramEdit::MasterBpm`.
pub(super) fn tap_tempo(
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    now: f64,
) {
    let now_ms = (now * 1000.0) as u32;
    match state.program_ui.clock.tap(now_ms) {
        Some(bpm) => {
            modern.bpm = bpm;
            audio.send_command(AudioCommand::Program(ProgramEdit::MasterBpm(bpm)));
            modern.show_toast(format!("Clock {bpm:.1} BPM"), now);
        }
        None => modern.show_toast("Tap tempo: keep tapping (4 taps)", now),
    }
}

fn next_program_index(current: Option<usize>, len: usize, delta: isize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let idx = match current {
        Some(cur) => (cur as isize + delta).rem_euclid(len as isize) as usize,
        None if delta >= 0 => 0,
        None => len - 1,
    };
    Some(idx)
}

pub(super) fn step_program(
    delta: isize,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    library: &mut BackupLibraryState,
    now: f64,
) {
    let ordered = library.ordered_program_entries();

    if ordered.is_empty() {
        modern.browser_open = true;
        modern.show_toast("Load an .ns4b Sound Bank to step presets", now);
        return;
    }

    let cur_idx = modern
        .last_program_entry
        .as_deref()
        .and_then(|last| ordered.iter().position(|e| e == last))
        .or_else(|| {
            ordered.iter().position(|e| {
                library
                    .program_slot_label(e)
                    .is_some_and(|(hw, _)| hw.eq_ignore_ascii_case(&state.prog_id))
            })
        });

    if let Some(next_idx) = next_program_index(cur_idx, ordered.len(), delta) {
        let entry = ordered[next_idx].clone();
        library.load_program_entry(&entry, state, audio);
        if let Some((hw, _)) = library.program_slot_label(&entry) {
            state.prog_id = hw;
        }
        modern.last_program_entry = Some(entry.clone());
        modern.browser_selected = Some(entry);
        modern.dirty = false;
        modern.show_toast(
            format!("Loaded {} · {}", state.prog_id, state.prog_title),
            now,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn program_stepper_wraps_forward_and_backward() {
        assert_eq!(next_program_index(None, 0, 1), None);
        assert_eq!(next_program_index(None, 5, 1), Some(0));
        assert_eq!(next_program_index(None, 5, -1), Some(4));
        assert_eq!(next_program_index(Some(0), 5, -1), Some(4));
        assert_eq!(next_program_index(Some(4), 5, 1), Some(0));
        assert_eq!(next_program_index(Some(2), 5, 1), Some(3));
    }

    #[test]
    fn tap_tempo_sets_the_master_clock_after_four_taps() {
        let (audio, rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        for i in 0..3 {
            tap_tempo(&mut state, &mut modern, &audio, 10.0 + f64::from(i) * 0.5);
        }
        assert!(rx.try_recv().is_err(), "no tempo before the fourth tap");
        tap_tempo(&mut state, &mut modern, &audio, 11.5);
        assert!((modern.bpm - 120.0).abs() < 0.5, "{}", modern.bpm);
        match rx.try_recv() {
            Ok(AudioCommand::Program(ProgramEdit::MasterBpm(bpm))) => {
                assert!((bpm - 120.0).abs() < 0.5)
            }
            _ => panic!("expected MasterBpm"),
        }
    }

    #[test]
    fn panic_centres_the_pitch_bend_it_shows_centred() {
        let (audio, rx) = AudioHandle::new();
        let mut state = Stage4PanelState {
            pitch_stick: 0.6,
            ..Default::default()
        };
        panic(&mut state, &audio);
        assert!(rx.try_iter().any(|c| matches!(
            c,
            AudioCommand::Keyboard(MidiEvent::PitchBend { value: 8192, .. })
        )));
    }
}
