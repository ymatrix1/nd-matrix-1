//! In-window overlays for the ND Matrix 1 Modern VST UI (zero OS pop-up windows):
//! 1. Preset Browser (Scope tabs, Search, Favorites, Programs/Pianos/Samples/User Presets)
//! 2. Save / Create Preset Modal
//! 3. 10-Section Settings Sidebar (wired to AudioDevices #739, MidiPorts, OsUpdatePanel, Library)
//! 4. Auto-Opening First-Run Quick Setup Wizard

mod appearance;
pub use output_trim::OUTPUT_TRIM_ID;
mod browser;
mod fw_message;
mod inspector_layers;
pub(crate) mod memory_protect;
mod output_trim;
mod pedal_meter;
mod piano_list;
mod save;
mod settings;
mod setup;
pub(crate) mod sound_library;

pub(crate) use browser::current_fav_key;
pub use browser::render_preset_browser;
use fw_message::show_program_message;
pub use save::render_save_modal;
pub use settings::render_settings_drawer;
pub use setup::render_setup_wizard;
pub use sound_library::SoundLibraryUi;

use crate::file_picker::PickPoll;
use crate::library::BackupLibraryState;
use crate::modern_ui::state::{ModernUiState, PickTarget};
use crate::os_update_panel::OsUpdatePanel;
use egui::Color32;
use std::path::Path;
use std::time::Duration;

/// The hint of an empty firmware path field: the file in effect (issue #1779), else how to give
/// one. The field is restored from `modern_ui.json`, but the file can come from the shared firmware
/// setting (`ns4 firmware set`, another host) or `NS4_WAVE_TABLES`, which that file does not hold.
/// A hint, not the field's value, so it is never saved as the user's choice.
pub(crate) fn firmware_hint(os_update: &OsUpdatePanel) -> String {
    match os_update.path() {
        Some(path) => path.display().to_string(),
        None => "Paste path or drop OS updater file...".into(),
    }
}

/// Applies a firmware / OS updater path (cleaning quotes/whitespace) and shows validation feedback.
pub(crate) fn apply_firmware_path(
    raw: &str,
    modern: &mut ModernUiState,
    os_update: &mut OsUpdatePanel,
    now: f64,
) {
    let cleaned = crate::clipboard::clean_pasted_path(raw);
    modern.firmware_path_input = cleaned.clone();
    os_update.use_file(&cleaned);
    let msg = os_update
        .message()
        .unwrap_or("Firmware file checked")
        .to_string();
    modern.show_toast(msg, now);
}

/// Opens a primary Sound Bank (`.ns4b` or bundle), clears extra merged banks, and persists it.
pub(crate) fn apply_primary_bank_path(
    path: &Path,
    modern: &mut ModernUiState,
    library: &mut BackupLibraryState,
    now: f64,
) {
    modern.bank_path_input = path.display().to_string();
    match library.open_backup_path(path) {
        Ok(()) => {
            modern.extra_bank_paths.clear();
            if modern.persist_paths {
                crate::modern_ui::persist::persist_library_path(path);
            }
            modern.show_toast("Sound library loaded & saved!", now);
        }
        Err(e) => modern.show_toast(format!("Error: {e}"), now),
    }
}

/// Merges a `.ns4b` bank or bundle into the catalog (becomes primary if none was open).
pub(crate) fn apply_merge_bank_path(
    path: &Path,
    modern: &mut ModernUiState,
    library: &mut BackupLibraryState,
    now: f64,
) {
    let label = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("bank")
        .to_string();
    match library.add_backup_path(path) {
        Ok(report) => {
            let paths = library.bank_paths();
            if let Some(first) = paths.first() {
                modern.bank_path_input = first.display().to_string();
                if modern.persist_paths {
                    crate::modern_ui::persist::persist_library_path(first);
                }
            }
            modern.extra_bank_paths = paths
                .into_iter()
                .skip(1)
                .map(|b| b.display().to_string())
                .collect();
            modern.show_toast(report.summary(&label), now);
        }
        Err(e) => modern.show_toast(format!("Error: {e}"), now),
    }
}

/// Polls any off-thread native file dialog in `modern.pending_pick` and applies its result.
/// A single file ([`crate::file_picker::LOOSE_EXTS`]) is returned instead: the caller opens it
/// like a dropped one (`drop::open_loose_file`), which needs the panel and the engine.
pub(crate) fn poll_pending_file_pick(
    ctx: &egui::Context,
    modern: &mut ModernUiState,
    library: &mut BackupLibraryState,
    os_update: &mut OsUpdatePanel,
    now: f64,
) -> Option<std::path::PathBuf> {
    let (target, pick) = modern.pending_pick.as_ref()?;
    let target = *target;
    match pick.poll() {
        PickPoll::Pending => {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        PickPoll::Done(chosen) => {
            modern.pending_pick = None;
            if let Some(path) = chosen {
                let bank_target = matches!(target, PickTarget::PrimaryBank | PickTarget::MergeBank);
                if crate::file_picker::is_piano_path(&path)
                    || bank_target && crate::file_picker::is_loose_path(&path)
                {
                    return Some(path);
                }
                match target {
                    PickTarget::SoundFolder => {
                        modern.sound_library.folder_input = path.display().to_string();
                        modern.sound_library.scan(library);
                    }
                    PickTarget::Firmware => {
                        apply_firmware_path(&path.display().to_string(), modern, os_update, now);
                    }
                    PickTarget::PrimaryBank => {
                        apply_primary_bank_path(&path, modern, library, now);
                    }
                    PickTarget::MergeBank => {
                        apply_merge_bank_path(&path, modern, library, now);
                    }
                }
            }
        }
    }
    None
}

pub(super) fn paint_backdrop(
    ctx: &egui::Context,
    id: &str,
    alpha: u8,
    allow_click_close: bool,
) -> bool {
    let screen = ctx.screen_rect();
    let mut clicked_outside = false;
    egui::Area::new(egui::Id::new(id))
        .fixed_pos(screen.min)
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            let resp = ui.allocate_response(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(
                screen,
                0.0,
                Color32::from_rgba_unmultiplied(6, 8, 13, alpha),
            );
            if allow_click_close && resp.clicked() {
                clicked_outside = true;
            }
        });
    clicked_outside
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::AudioHandle;
    use crate::file_picker::PendingPick;
    use crate::panel::Stage4PanelState;
    use std::path::PathBuf;
    use std::time::Instant;

    #[test]
    fn all_overlays_render_cleanly_in_headless_egui() {
        let ctx = egui::Context::default();
        let (audio, _rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(false);
        modern.browser_open = true;
        modern.save_modal_open = true;
        modern.settings_open = true;
        let mut library = BackupLibraryState::new();
        let mut os_update = OsUpdatePanel::new(None, None);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            render_preset_browser(ctx, &mut state, &mut modern, &audio, &mut library);
            render_save_modal(ctx, &mut state, &mut modern, &audio, &library);
            let mut menu = Default::default();
            render_settings_drawer(
                ctx,
                &mut modern,
                &mut menu,
                &audio,
                &mut library,
                &mut os_update,
            );
            render_setup_wizard(ctx, &mut modern, &audio, &mut library, &mut os_update);
        });
    }

    #[test]
    fn poll_pending_file_pick_covers_pending_cancelled_and_all_targets() {
        use crate::library::support::build_synthetic_zip_stored;

        let ctx = egui::Context::default();
        let mut modern = ModernUiState::new(true);
        modern.persist_paths = false;
        let mut library = BackupLibraryState::new();
        let mut os_update = OsUpdatePanel::new(None, None);

        // 1. Held-open worker stays pending across frames until released, then cancels cleanly.
        let (release_tx, release_rx) = crossbeam_channel::unbounded::<()>();
        modern.pending_pick = Some((
            PickTarget::PrimaryBank,
            PendingPick::spawn_with(move || {
                let _ = release_rx.recv();
                None
            })
            .expect("thread"),
        ));
        poll_pending_file_pick(&ctx, &mut modern, &mut library, &mut os_update, 1.0);
        assert!(modern.pending_pick.is_some());
        assert!(modern.bank_path_input.is_empty());

        release_tx.send(()).unwrap();
        let start = Instant::now();
        while modern.pending_pick.is_some() && start.elapsed() < Duration::from_secs(5) {
            poll_pending_file_pick(&ctx, &mut modern, &mut library, &mut os_update, 1.1);
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(modern.pending_pick.is_none());
        assert!(modern.bank_path_input.is_empty());
        assert!(library.programs.is_empty());

        // 2. PrimaryBank opens the selected archive and clears any extra merged banks.
        let primary =
            std::env::temp_dir().join(format!("ndm1-pick-primary-{}.ns4b", std::process::id()));
        std::fs::write(
            &primary,
            build_synthetic_zip_stored(&[("Program/Bank A/11 Primary.ns4p", b"p1")]),
        )
        .unwrap();
        let primary_ret = primary.clone();
        modern.extra_bank_paths.push("old.ns4b".into());
        modern.pending_pick = Some((
            PickTarget::PrimaryBank,
            PendingPick::spawn_with(move || Some(primary_ret)).expect("thread"),
        ));
        let start = Instant::now();
        while modern.pending_pick.is_some() && start.elapsed() < Duration::from_secs(5) {
            poll_pending_file_pick(&ctx, &mut modern, &mut library, &mut os_update, 2.0);
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(modern.pending_pick.is_none());
        assert_eq!(modern.bank_path_input, primary.display().to_string());
        assert!(modern.extra_bank_paths.is_empty());
        assert_eq!(library.programs.len(), 1);

        // 3. MergeBank appends to the open library and updates extra_bank_paths.
        let merged =
            std::env::temp_dir().join(format!("ndm1-pick-merge-{}.ns4b", std::process::id()));
        std::fs::write(
            &merged,
            build_synthetic_zip_stored(&[("Program/Bank A/12 Merged.ns4p", b"m1")]),
        )
        .unwrap();
        let merged_ret = merged.clone();
        modern.pending_pick = Some((
            PickTarget::MergeBank,
            PendingPick::spawn_with(move || Some(merged_ret)).expect("thread"),
        ));
        let start = Instant::now();
        while modern.pending_pick.is_some() && start.elapsed() < Duration::from_secs(5) {
            poll_pending_file_pick(&ctx, &mut modern, &mut library, &mut os_update, 3.0);
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(modern.pending_pick.is_none());
        assert_eq!(library.programs.len(), 2);
        assert_eq!(modern.extra_bank_paths, vec![merged.display().to_string()]);

        // Single files come back to the caller, which opens them like dropped ones; the open
        // backup stays.
        for name in ["a.ns4y", "a.ns4p", "a.NSMP4", "a.npno"] {
            let target = PickTarget::PrimaryBank;
            let pick = PendingPick::spawn_with(move || Some(PathBuf::from(name))).expect("thread");
            modern.pending_pick = Some((target, pick));
            let start = Instant::now();
            let mut got = None;
            while modern.pending_pick.is_some() && start.elapsed() < Duration::from_secs(5) {
                got = poll_pending_file_pick(&ctx, &mut modern, &mut library, &mut os_update, 3.5);
                std::thread::sleep(Duration::from_millis(2));
            }
            assert_eq!(got, Some(PathBuf::from(name)));
            assert_eq!(library.programs.len(), 2);
        }

        // 4. Firmware selection applies path and sets status toast.
        modern.pending_pick = Some((
            PickTarget::Firmware,
            PendingPick::spawn_with(|| Some(PathBuf::from("/missing/NordOS.exe"))).expect("thread"),
        ));
        let start = Instant::now();
        while modern.pending_pick.is_some() && start.elapsed() < Duration::from_secs(5) {
            poll_pending_file_pick(&ctx, &mut modern, &mut library, &mut os_update, 4.0);
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(modern.pending_pick.is_none());
        assert_eq!(modern.firmware_path_input, "/missing/NordOS.exe");
        assert!(modern.active_toast(4.5).is_some());

        let _ = std::fs::remove_file(&primary);
        let _ = std::fs::remove_file(&merged);
    }

    /// Regression guard for #919: Modern UI overlays must never invoke `rfd` dialogs
    /// synchronously on the DAW host's UI thread; all native dialogs go through `PendingPick`.
    #[test]
    fn modern_ui_overlays_never_call_rfd_synchronously() {
        let forbidden = concat!("rfd::", "FileDialog");
        for (name, src) in [
            ("mod.rs", include_str!("mod.rs")),
            ("setup.rs", include_str!("setup.rs")),
            ("settings.rs", include_str!("settings.rs")),
            ("browser.rs", include_str!("browser.rs")),
        ] {
            let prod = src.split("#[cfg(test)]").next().unwrap_or(src);
            assert!(
                !prod.contains(forbidden),
                "{name} must not call {forbidden} directly on the UI thread"
            );
        }
    }

    #[test]
    fn the_firmware_hint_names_the_file_in_effect_and_nothing_is_saved() {
        let os = OsUpdatePanel::new(None, Some("/opt/NordOS.exe"));
        assert_eq!(firmware_hint(&os), "/opt/NordOS.exe");
        let none = OsUpdatePanel::new(None, None);
        assert!(firmware_hint(&none).starts_with("Paste path"));
        let modern = ModernUiState::new(true);
        let saved = crate::modern_ui::persist::snapshot(&modern, None);
        assert_eq!(saved.firmware_path, None);
    }
}
