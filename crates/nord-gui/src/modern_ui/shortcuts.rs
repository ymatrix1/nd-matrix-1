//! Window-level keyboard shortcuts of the Modern UI.
//!
//! Ctrl+K Preset Browser, Ctrl+S Save Preset, Ctrl+Plus / Ctrl+Minus / Ctrl+0 text size and Escape
//! (closes overlays, else leaves
//! morph assign). The Ctrl chords only act when [`ModernUiState::app_shortcuts`] is set: a DAW
//! plugin editor leaves them to the host.

use super::{ModernUiState, Stage4PanelState};

/// Smallest and largest text size (`ModernUiState::ui_scale`).
/// ASSUMED: UI range chosen by ear for legibility vs. fitting the 2x2 console, no hardware source.
pub const SCALE_RANGE: (f32, f32) = (0.85, 1.40);
/// Step of one text-size increase or decrease. ASSUMED: ~8 % feels like one font-size notch.
pub const SCALE_STEP: f32 = 0.08;

/// Applies this frame's shortcuts to `modern`.
pub fn handle(
    ctx: &egui::Context,
    state: &Stage4PanelState,
    modern: &mut ModernUiState,
    firmware_loaded: bool,
) {
    let (command, key) = ctx.input(|i| {
        let key = |k| i.key_pressed(k);
        (
            i.modifiers.command && modern.app_shortcuts,
            (
                key(egui::Key::K),
                key(egui::Key::S),
                key(egui::Key::Plus) || key(egui::Key::Equals),
                key(egui::Key::Minus),
                key(egui::Key::Num0),
                key(egui::Key::Escape),
            ),
        )
    });
    let (k, s, plus, minus, zero, escape) = key;
    if command && k {
        modern.browser_open = !modern.browser_open;
    }
    if command && s {
        modern.open_save_modal_for_current(&state.prog_id, &state.prog_title);
    }
    if command && plus {
        modern.ui_scale = (modern.ui_scale + SCALE_STEP).clamp(SCALE_RANGE.0, SCALE_RANGE.1);
    }
    if command && minus {
        modern.ui_scale = (modern.ui_scale - SCALE_STEP).clamp(SCALE_RANGE.0, SCALE_RANGE.1);
    }
    if command && zero {
        modern.ui_scale = 1.0;
    }
    if escape {
        // EXIT leaves morph assign (manual p.39). An open overlay is what Escape closes first.
        let overlay = modern.browser_open
            || modern.save_modal_open
            || modern.settings_open
            || modern.setup_wizard_open;
        if !overlay {
            modern.morph_assign_source = None;
        }
        modern.browser_open = false;
        modern.save_modal_open = false;
        modern.settings_open = false;
        if firmware_loaded {
            modern.setup_wizard_open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: egui::Key, app_shortcuts: bool) -> ModernUiState {
        let mut modern = ModernUiState::new(true);
        modern.app_shortcuts = app_shortcuts;
        let state = Stage4PanelState::default();
        let ctx = egui::Context::default();
        let raw = egui::RawInput {
            events: vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            }],
            modifiers: egui::Modifiers::COMMAND,
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| handle(ctx, &state, &mut modern, true));
        modern
    }

    #[test]
    fn escape_closes_an_overlay_first_and_then_leaves_morph_assign() {
        let state = Stage4PanelState::default();
        let ctx = egui::Context::default();
        let escape = |modern: &mut ModernUiState| {
            let raw = egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| handle(ctx, &state, modern, true));
        };
        // Cancel a store (the Save window), leave the preset library, leave the menus.
        let overlays: [fn(&mut ModernUiState) -> &mut bool; 3] = [
            |m| &mut m.save_modal_open,
            |m| &mut m.browser_open,
            |m| &mut m.settings_open,
        ];
        for open in overlays {
            let mut modern = ModernUiState::new(false);
            modern.morph_assign_source = Some(1);
            *open(&mut modern) = true;
            escape(&mut modern);
            assert!(!*open(&mut modern));
            assert_eq!(modern.morph_assign_source, Some(1), "first the overlay");
            escape(&mut modern);
            assert_eq!(modern.morph_assign_source, None);
        }
    }

    #[test]
    fn ctrl_chords_act_in_the_standalone_app() {
        assert!(press(egui::Key::K, true).browser_open);
        assert!(press(egui::Key::S, true).save_modal_open);
        assert!((press(egui::Key::Plus, true).ui_scale - 1.08).abs() < 1e-5);
        assert!((press(egui::Key::Minus, true).ui_scale - 0.92).abs() < 1e-5);
    }

    #[test]
    fn ctrl_chords_are_left_to_the_daw_in_a_plugin_editor() {
        // Ctrl+S in a DAW saves the project; it must not open the Save modal over the editor.
        for key in [
            egui::Key::K,
            egui::Key::S,
            egui::Key::Plus,
            egui::Key::Minus,
        ] {
            let m = press(key, false);
            assert!(!m.browser_open && !m.save_modal_open, "{key:?}");
            assert!((m.ui_scale - 1.0).abs() < 1e-6, "{key:?}");
        }
    }
}
