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

#[derive(Debug, Clone, PartialEq, Eq)]
enum StepItem {
    User(String),
    Program(String),
}

fn ordered_step_items(modern: &ModernUiState, library: &BackupLibraryState) -> Vec<StepItem> {
    modern
        .user_presets
        .iter()
        .map(|up| StepItem::User(up.id.clone()))
        .chain(
            library
                .ordered_program_entries()
                .into_iter()
                .map(StepItem::Program),
        )
        .collect()
}

fn current_step_index(
    items: &[StepItem],
    state: &Stage4PanelState,
    modern: &ModernUiState,
    library: &BackupLibraryState,
) -> Option<usize> {
    items
        .iter()
        .position(|item| matches!(item, StepItem::User(id) if id == &state.prog_id))
        .or_else(|| {
            modern.last_program_entry.as_deref().and_then(|last| {
                items
                    .iter()
                    .position(|item| matches!(item, StepItem::Program(e) if e == last))
            })
        })
        .or_else(|| {
            items.iter().position(|item| {
                matches!(item, StepItem::Program(e) if library
                    .program_slot_label(e)
                    .is_some_and(|(hw, _)| hw.eq_ignore_ascii_case(&state.prog_id)))
            })
        })
}

pub(super) fn step_program(
    delta: isize,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    library: &mut BackupLibraryState,
    now: f64,
) {
    let items = ordered_step_items(modern, library);

    if items.is_empty() {
        modern.browser_open = true;
        modern.show_toast("Load a sound library or save a preset to step", now);
        return;
    }

    // An entry that cannot be loaded is skipped, so one broken entry does not block the arrow:
    // the stepper moves on in the same direction, at most once round the list. There is one
    // toast, so the first failure is named in the one that stays.
    let mut skipped: Option<String> = None;
    let mut cur = current_step_index(&items, state, modern, library);
    for _ in 0..items.len() {
        let Some(next_idx) = next_program_index(cur, items.len(), delta) else {
            return;
        };
        cur = Some(next_idx);
        match load_step_item(&items[next_idx], state, modern, library, audio, now) {
            Ok(()) => {
                if let Some(e) = skipped {
                    let done = modern.active_toast(now).unwrap_or_default().to_owned();
                    modern.show_toast(format!("{done}. Skipped: {e}"), now);
                }
                return;
            }
            Err(e) => {
                skipped.get_or_insert(e);
            }
        }
    }
    if let Some(e) = skipped {
        modern.show_toast(e, now);
    }
}

/// Loads one stepper item and makes it the current program. `Err` leaves the panel unchanged.
fn load_step_item(
    item: &StepItem,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    library: &mut BackupLibraryState,
    audio: &AudioHandle,
    now: f64,
) -> Result<(), String> {
    match item {
        StepItem::User(id) => {
            let Some(up) = modern.find_user_preset(id).cloned() else {
                return Ok(());
            };
            if let Some(path) = &up.file {
                library.load_stored_program(path, &up.name, state, audio)?;
            } else {
                state.prog_title = up.name.clone();
                state.organ_drawbars = up.drawbars;
                state.synth_cutoff = up.synth_cutoff;
                state.synth_resonance = up.synth_res;
                audio.send_command(AudioCommand::SetDrawbars(up.drawbars));
                audio.send_command(AudioCommand::SetSynthCutoff(up.synth_cutoff));
                audio.send_command(AudioCommand::SetSynthResonance(up.synth_res));
            }
            state.prog_id = up.id.clone();
            modern.browser_selected = Some(up.id);
            modern.dirty = false;
            modern.show_toast(
                format!("Loaded {} · {}", state.prog_id, state.prog_title),
                now,
            );
        }
        StepItem::Program(entry) => {
            if !library.load_program_entry(entry, state, audio) {
                let error = library.error_message.clone();
                return Err(error.unwrap_or_else(|| format!("Failed to load '{entry}'")));
            }
            if let Some((hw, _)) = library.program_slot_label(entry) {
                state.prog_id = hw;
            }
            modern.last_program_entry = Some(entry.clone());
            modern.browser_selected = Some(entry.clone());
            modern.dirty = false;
            modern.show_toast(
                format!("Loaded {} · {}", state.prog_id, state.prog_title),
                now,
            );
        }
    }
    Ok(())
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
    fn step_program_cycles_through_user_presets_without_a_backup() {
        let (audio, rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let mut library = BackupLibraryState::new();

        // Save two user presets (inserted at index 0, so list is [U:02, U:01]).
        modern.save_name = "First".into();
        let first = modern.save_new_user_preset([8, 0, 0, 0, 0, 0, 0, 0, 0], 0.25, 0.1);
        modern.save_name = "Second".into();
        let second = modern.save_new_user_preset([0, 8, 8, 0, 0, 0, 0, 0, 0], 0.75, 0.4);
        state.prog_id = first.clone();
        state.prog_title = "First".into();
        modern.dirty = true;

        // Stepping forward wraps from U:01 (index 1) to U:02 (index 0).
        step_program(1, &mut state, &mut modern, &audio, &mut library, 1.0);
        assert!(!modern.browser_open);
        assert!(!modern.dirty);
        assert_eq!(state.prog_id, second);
        assert_eq!(state.prog_title, "Second");
        assert_eq!(state.organ_drawbars, [0, 8, 8, 0, 0, 0, 0, 0, 0]);
        assert!((state.synth_cutoff - 0.75).abs() < 1e-6);
        assert!((state.synth_resonance - 0.4).abs() < 1e-6);
        assert_eq!(modern.browser_selected.as_deref(), Some(second.as_str()));
        assert!(rx
            .try_iter()
            .any(|c| matches!(c, AudioCommand::SetDrawbars([0, 8, 8, 0, 0, 0, 0, 0, 0]))));

        // Stepping backward wraps from U:02 back to U:01.
        step_program(-1, &mut state, &mut modern, &audio, &mut library, 2.0);
        assert_eq!(state.prog_id, first);
        assert_eq!(state.prog_title, "First");
        assert_eq!(state.organ_drawbars, [8, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert!((state.synth_cutoff - 0.25).abs() < 1e-6);
        assert!((state.synth_resonance - 0.1).abs() < 1e-6);
    }

    #[test]
    fn current_step_index_prefers_active_user_preset_over_last_archive_entry() {
        let mut modern = ModernUiState::new(true);
        let mut library = BackupLibraryState::new();
        library.programs = vec!["Program/Bank A/Factory.ns4p".to_string()];
        modern.last_program_entry = Some("Program/Bank A/Factory.ns4p".to_string());
        modern.save_name = "Mine".into();
        let id = modern.save_new_user_preset([8; 9], 0.5, 0.2);

        let items = ordered_step_items(&modern, &library);
        assert_eq!(
            items,
            vec![
                StepItem::User(id.clone()),
                StepItem::Program("Program/Bank A/Factory.ns4p".to_string()),
            ]
        );

        let mut state = Stage4PanelState {
            prog_id: id,
            ..Default::default()
        };
        assert_eq!(
            current_step_index(&items, &state, &modern, &library),
            Some(0)
        );

        state.prog_id = "A:11".to_string();
        assert_eq!(
            current_step_index(&items, &state, &modern, &library),
            Some(1)
        );
    }

    #[test]
    fn step_program_skips_a_user_preset_whose_file_cannot_be_read() {
        let (audio, _rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let mut library = BackupLibraryState::new();

        // List is [U:03, U:02, U:01]; the middle one points at a file that does not exist.
        modern.save_name = "One".into();
        let first = modern.save_new_user_preset([8, 0, 0, 0, 0, 0, 0, 0, 0], 0.1, 0.1);
        modern.save_name = "Two".into();
        modern.save_new_user_preset([0, 8, 0, 0, 0, 0, 0, 0, 0], 0.2, 0.2);
        modern.save_name = "Three".into();
        let third = modern.save_new_user_preset([0, 0, 8, 0, 0, 0, 0, 0, 0], 0.3, 0.3);
        modern.user_presets[1].file = Some(std::path::PathBuf::from("/nonexistent/x.ns4p"));
        state.prog_id = third.clone();
        state.prog_title = "Three".into();

        // Next from U:03 must step over the broken U:02 and land on U:01, not stay on U:03.
        step_program(1, &mut state, &mut modern, &audio, &mut library, 1.0);
        assert_eq!(state.prog_id, first);
        assert_eq!(state.prog_title, "One");
    }

    #[test]
    fn a_skipped_preset_is_named_in_the_toast_that_stays() {
        let (audio, _rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let mut library = BackupLibraryState::new();
        modern.save_name = "One".into();
        modern.save_new_user_preset([8; 9], 0.1, 0.1);
        modern.save_name = "Two".into();
        modern.save_new_user_preset([0; 9], 0.2, 0.2);
        modern.save_name = "Three".into();
        state.prog_id = modern.save_new_user_preset([1; 9], 0.3, 0.3);
        modern.user_presets[1].file = Some("/nonexistent/x.ns4p".into());

        step_program(1, &mut state, &mut modern, &audio, &mut library, 1.0);
        let toast = modern.active_toast(1.0).unwrap();
        assert!(toast.starts_with("Loaded "), "{toast}");
        assert!(toast.contains("Skipped"), "{toast}");
        assert!(toast.contains("x.ns4p"), "{toast}");
    }

    #[test]
    fn archive_entries_that_fail_to_load_do_not_block_the_arrow() {
        let (audio, _rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let mut library = BackupLibraryState::new();
        // listed, with no open library behind them: neither can load
        library.programs = vec![
            "Program/Bank A/One.ns4p".into(),
            "Program/Bank A/Two.ns4p".into(),
        ];
        modern.save_name = "First".into();
        let first = modern.save_new_user_preset([8; 9], 0.1, 0.1);
        modern.save_name = "Second".into();
        let second = modern.save_new_user_preset([0; 9], 0.2, 0.2);
        state.prog_id = first;

        step_program(1, &mut state, &mut modern, &audio, &mut library, 1.0);
        assert_eq!(state.prog_id, second);
        assert_eq!(modern.last_program_entry, None);
    }

    #[test]
    fn step_program_loads_a_stored_program_file() {
        let (audio, _rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let mut library = BackupLibraryState::new();
        let path = std::env::temp_dir().join(format!("ns4_step_{}.ns4p", std::process::id()));
        let program = nord_core::cbin::ProgramDecoded::default();
        std::fs::write(&path, program.to_cbin_file(0, 0).unwrap().to_bytes()).unwrap();
        modern.save_name = "Stored".into();
        let id = modern.save_new_user_preset([0; 9], 0.5, 0.2);
        modern.user_presets[0].file = Some(path.clone());

        step_program(1, &mut state, &mut modern, &audio, &mut library, 1.0);
        let _ = std::fs::remove_file(&path);
        assert_eq!(state.prog_id, id);
        assert_eq!(state.prog_title, "Stored");
        assert_eq!(library.error_message, None);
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
