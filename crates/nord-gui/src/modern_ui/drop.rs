//! Shared drag-and-drop handler for both standalone `nd-matrix-1` and DAW plugin editors.

use crate::audio::AudioHandle;
use crate::file_picker;
use crate::library::{BackupLibraryState, Opened};
use crate::modern_ui::overlays::{apply_firmware_path, apply_merge_bank_path};
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::theme::{accent_piano, dim_accent};
use crate::os_update_panel::OsUpdatePanel;
use crate::panel::Stage4PanelState;
use egui::{Align2, Color32, FontId, Order, Stroke, Vec2};
use std::path::Path;

/// Handles files dropped onto the window (`.ns4b`/bundles, the single files of
/// [`file_picker::LOOSE_EXTS`], and OS updates `.exe`/`.dmg`/`.bin`/`.zip`) and paints a subtle drop hint while hovering files.
pub fn handle_dropped_files(
    ctx: &egui::Context,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    library: &mut BackupLibraryState,
    os_update: &mut OsUpdatePanel,
) {
    let now = ctx.input(|i| i.time);
    let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
    if hovering {
        paint_drop_hint(ctx);
    }

    let dropped = ctx.input(|i| i.raw.dropped_files.clone());
    for file in dropped {
        if let Some(path) = &file.path {
            handle_dropped_path(path, state, modern, audio, library, os_update, now);
        } else if let Some(bytes) = &file.bytes {
            library.load_dropped_bytes(&file.name, bytes);
        }
    }
}

fn handle_dropped_path(
    path: &Path,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    library: &mut BackupLibraryState,
    os_update: &mut OsUpdatePanel,
    now: f64,
) {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some(e) if file_picker::is_library_ext(e) => {
            super::layer_ops::sync_load_targets(&modern.kb, library);
            apply_merge_bank_path(path, modern, library, now);
        }
        _ if file_picker::is_loose_path(path) => {
            open_loose_file(path, state, modern, audio, library, now);
        }
        Some("exe") | Some("dmg") | Some("bin") | Some("zip") => {
            let s = path.display().to_string();
            apply_firmware_path(&s, modern, os_update, now);
        }
        _ => modern.show_toast("Unsupported file type", now),
    }
}

/// How long the notice about an ignored settings file stays (longer than a normal toast: it
/// has to be read).
const IGNORED_TOAST_SECS: f64 = 6.0;

/// Opens one single file ([`file_picker::LOOSE_EXTS`]), dropped or picked. Pianos and samples go
/// to the focused layer; a CBIN file goes where its header tag says.
pub(super) fn open_loose_file(
    path: &Path,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    library: &mut BackupLibraryState,
    now: f64,
) {
    super::layer_ops::sync_load_targets(&modern.kb, library);
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some("npno") | Some("sfz") => {
            library.request_piano_file(path.to_path_buf(), library.piano_slot_b);
            modern.show_toast("Loading Piano...", now);
        }
        Some("nsmp4") => {
            library.request_sample_file(path.to_path_buf(), library.synth_layer_idx);
            modern.show_toast("Loading Sample (.nsmp4)...", now);
        }
        _ => match library.open_cbin_file(path, state, audio) {
            Ok(Opened::Program(name)) => modern.show_toast(format!("Loaded program: {name}"), now),
            Ok(Opened::Preset(section, name)) => {
                modern.show_toast(format!("Loaded {section:?} preset: {name}"), now);
            }
            Ok(Opened::SettingsIgnored) => {
                let msg = "Settings file (.ns4t) not applied: all of its system, pedal and MIDI \
                           settings are ignored";
                modern.toast = Some((msg.to_string(), now + IGNORED_TOAST_SECS));
            }
            Err(e) => modern.show_toast(format!("Error: {e}"), now),
        },
    }
}

fn paint_drop_hint(ctx: &egui::Context) {
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("ndm1_drop_overlay"))
        .fixed_pos(screen.min)
        .order(Order::Tooltip)
        .interactable(false)
        .show(ctx, |ui| {
            let p = ui.painter();
            p.rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(6, 10, 18, 160));
            let box_rect = screen.shrink2(Vec2::splat(24.0));
            p.rect(
                box_rect,
                crate::modern_ui::theme::corner(12),
                dim_accent(accent_piano(), 24),
                Stroke::new(2.0_f32, accent_piano()),
                egui::StrokeKind::Inside,
            );
            p.text(
                screen.center(),
                Align2::CENTER_CENTER,
                "Drop Firmware updater or Sound Bank (.ns4b / .ns4pbundle) to load",
                FontId::proportional(15.0),
                Color32::WHITE,
            );
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::support::build_synthetic_zip_stored;

    #[test]
    fn an_unsupported_drop_says_so() {
        let ctx = egui::Context::default();
        let (audio, _rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let mut library = BackupLibraryState::new();
        let mut os_update = OsUpdatePanel::new(None, None);
        let raw = egui::RawInput {
            dropped_files: vec![egui::DroppedFile {
                path: Some("notes.txt".into()),
                ..Default::default()
            }],
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| {
            handle_dropped_files(
                ctx,
                &mut state,
                &mut modern,
                &audio,
                &mut library,
                &mut os_update,
            );
        });
        assert_eq!(modern.active_toast(0.0), Some("Unsupported file type"));
    }

    fn temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("ndm1-drop-{}-{name}", std::process::id()))
    }

    #[test]
    fn dropped_ns4b_opens_library_and_invalid_firmware_sets_toast() {
        let bank = temp_path("test.ns4b");
        let bytes = build_synthetic_zip_stored(&[
            ("Program/Bank A/11 Lead Test.ns4p", b"dummy"),
            ("Program/Bank A/12 Pad Test.ns4p", b"dummy"),
        ]);
        std::fs::write(&bank, bytes).unwrap();
        let bad_fw = temp_path("bad.exe");
        std::fs::write(&bad_fw, b"not-a-nord-os").unwrap();

        let ctx = egui::Context::default();
        let (audio, _rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        modern.persist_paths = false;
        let mut library = BackupLibraryState::new();
        let mut os_update = OsUpdatePanel::new(None, None);

        let raw = egui::RawInput {
            dropped_files: vec![
                egui::DroppedFile {
                    path: Some(bank.clone()),
                    ..Default::default()
                },
                egui::DroppedFile {
                    path: Some(bad_fw.clone()),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| {
            handle_dropped_files(
                ctx,
                &mut state,
                &mut modern,
                &audio,
                &mut library,
                &mut os_update,
            );
        });

        assert_eq!(library.programs.len(), 2);
        assert_eq!(modern.bank_path_input, bank.display().to_string());
        assert_eq!(modern.firmware_path_input, bad_fw.display().to_string());
        assert!(modern.toast.is_some());

        let _ = std::fs::remove_file(&bank);
        let _ = std::fs::remove_file(&bad_fw);
    }

    #[test]
    fn single_files_drop_into_the_engine_and_a_settings_file_names_what_it_ignores() {
        use nord_core::cbin::{PresetSection, SectionPreset};
        let preset = temp_path("Drop Organ.ns4o");
        let file = SectionPreset::init(PresetSection::Organ)
            .to_file(0, 0, 0)
            .unwrap();
        std::fs::write(&preset, file.to_bytes()).unwrap();
        // A `.ns4t` of the right size and schema; no field of it is read.
        let mut bytes = file.to_bytes()[..48].to_vec();
        bytes[8..12].copy_from_slice(b"ns4t");
        bytes[20..24].copy_from_slice(&0x6Cu32.to_le_bytes());
        bytes[46..48].copy_from_slice(&0x6Cu16.to_be_bytes());
        bytes.resize(124, 0);
        let settings = temp_path("Settings.ns4t");
        std::fs::write(&settings, bytes).unwrap();

        let ctx = egui::Context::default();
        let (audio, rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let mut library = BackupLibraryState::new();
        let mut os_update = OsUpdatePanel::new(None, None);
        let mut drop = |path: &std::path::Path, modern: &mut ModernUiState| {
            let raw = egui::RawInput {
                dropped_files: vec![egui::DroppedFile {
                    path: Some(path.to_path_buf()),
                    ..Default::default()
                }],
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| {
                handle_dropped_files(
                    ctx,
                    &mut state,
                    modern,
                    &audio,
                    &mut library,
                    &mut os_update,
                );
            });
        };
        drop(&preset, &mut modern);
        assert!(modern
            .active_toast(0.0)
            .is_some_and(|t| t.starts_with("Loaded Organ preset: ")));
        assert!(rx.try_iter().count() > 0);
        drop(&settings, &mut modern);
        let toast = modern.active_toast(4.0).expect("stays long enough to read");
        assert!(
            toast.contains("system, pedal and MIDI settings are ignored"),
            "{toast}"
        );
        assert_eq!(rx.try_iter().count(), 0);

        let _ = std::fs::remove_file(&preset);
        let _ = std::fs::remove_file(&settings);
    }
}
