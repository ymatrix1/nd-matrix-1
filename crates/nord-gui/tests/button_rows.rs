//! The rows that pick the firmware file and the sound bank (Setup, and Settings > Library &
//! Firmware): every button and path field in them is one height (owner report on #1957).
//!
//! Linux only, like `ux_walkthrough.rs` (egui_kittest is a Linux dev dependency).
#![cfg(target_os = "linux")]

use egui::accesskit::Role;
use egui::Vec2;
use egui_kittest::{kittest::Queryable, Harness};
use nord_gui::audio::AudioHandle;
use nord_gui::library::BackupLibraryState;
use nord_gui::modern_ui::state::SettingsTab;
use nord_gui::modern_ui::theme::tokens;
use nord_gui::modern_ui::{apply_modern_visuals, render_modern_ui, ModernUiState};
use nord_gui::os_update_panel::OsUpdatePanel;
use nord_gui::panel::Stage4PanelState;

const ROW_BUTTONS: [&str; 10] = [
    "Paste",
    "Load",
    "Load Bank",
    "Select File...",
    "Select .ns4b...",
    "+ Add / Merge .ns4b...",
    "Skip for now",
    "Start Playing",
    "Select Folder...",
    "Scan",
];

/// Label and height of every row button and text field on screen.
fn heights(modern: ModernUiState) -> Vec<(String, f32)> {
    let (audio, _rx) = AudioHandle::new();
    let mut state = Stage4PanelState::default();
    let mut library = BackupLibraryState::new();
    let mut os = OsUpdatePanel::with_args(None, None, &[]);
    let mut modern = modern;
    modern.persist_paths = false;
    let mut h = Harness::builder()
        .with_size(Vec2::new(1280.0, 1400.0))
        .build(move |ctx| {
            apply_modern_visuals(ctx);
            render_modern_ui(ctx, &mut state, &mut modern, &audio, &mut library, &mut os);
        });
    h.run_steps(4);
    h.node()
        .query_all(egui_kittest::kittest::By::new().predicate(|_| true))
        .filter_map(|n| {
            let label = n.label().unwrap_or_default();
            let field = n.role() == Role::TextInput;
            if !field && !(n.role() == Role::Button && ROW_BUTTONS.contains(&label.as_str())) {
                return None;
            }
            let b = n.raw_bounds()?;
            let name = if field { "path field".into() } else { label };
            Some((name, (b.y1 - b.y0) as f32))
        })
        .collect()
}

fn check(screen: &str, found: Vec<(String, f32)>, expected: &[&str]) {
    for name in expected {
        assert!(
            found.iter().any(|(n, _)| n == name),
            "{screen}: no {name}: {found:?}"
        );
    }
    let odd: Vec<_> = found
        .iter()
        .filter(|(_, h)| (h - tokens::BUTTON_HEIGHT).abs() > 0.5)
        .collect();
    assert!(odd.is_empty(), "{screen}: {odd:?}");
}

#[test]
fn setup_rows_are_one_height() {
    let found = heights(ModernUiState::new(false));
    check(
        "setup",
        found,
        &[
            "Paste",
            "Load",
            "path field",
            "Start Playing",
            "Select File...",
            "Select .ns4b...",
        ],
    );
}

#[test]
fn library_and_firmware_rows_are_one_height() {
    let mut modern = ModernUiState::new(true);
    modern.setup_wizard_open = false;
    modern.settings_open = true;
    modern.settings_tab = SettingsTab::Library;
    check(
        "library",
        heights(modern),
        &[
            "Paste",
            "Load",
            "path field",
            "Select File...",
            "Select .ns4b...",
            "Select Folder...",
            "Scan",
        ],
    );
}
