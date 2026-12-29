//! Window-level keyboard shortcuts of the Modern UI.
//!
//! Ctrl+K Preset Browser, Ctrl+S Save Preset, Ctrl+Plus / Ctrl+Minus / Ctrl+0 text size and Escape
//! (closes overlays, else leaves
//! morph assign). The Ctrl chords only act when [`ModernUiState::app_shortcuts`] is set: a DAW
//! plugin editor leaves them to the host.

use super::{ModernUiState, Stage4PanelState};

/// Smallest and largest text size (`ModernUiState::ui_scale`).
/// ASSUMED: 85 % stays legible; 300 % is the largest display scale Windows offers for a 4K screen,
/// which a host that does not scale its plugin windows leaves to the editor (issue #994).
pub const SCALE_RANGE: (f32, f32) = (0.85, 3.0);
/// Text sizes up to this one apply whatever the window size. ASSUMED: the former largest size.
const ALWAYS_APPLIED_SCALE: f32 = 1.40;
/// The smallest layout in points that keeps every control reachable. ASSUMED: the smallest
/// window of the standalone app and the plugin's resize handle.
const MIN_LAYOUT: egui::Vec2 = egui::Vec2::new(720.0, 520.0);
/// Step of one text-size increase or decrease. ASSUMED: ~8 % feels like one font-size notch.
pub const SCALE_STEP: f32 = 0.08;

/// The zoom to apply for the text size `ui_scale` in a window of `window` logical pixels. Above
/// 140 % it stops where the layout would get smaller than [`MIN_LAYOUT`], so `A-` stays on screen;
/// a larger window lets the chosen size apply.
pub fn applied_zoom(ui_scale: f32, window: egui::Vec2) -> f32 {
    let scale = ui_scale.clamp(SCALE_RANGE.0, SCALE_RANGE.1);
    if scale <= ALWAYS_APPLIED_SCALE {
        return scale;
    }
    let fits = (window.x / MIN_LAYOUT.x).min(window.y / MIN_LAYOUT.y);
    scale.min(fits).max(ALWAYS_APPLIED_SCALE)
}

/// The window in logical pixels, as [`applied_zoom`] takes it.
pub fn window_size(ctx: &egui::Context) -> egui::Vec2 {
    ctx.screen_rect().size() * ctx.zoom_factor()
}

/// The text size after one `A+`. It stops at the largest zoom `window` allows, and keeps a larger
/// stored size (chosen in a larger window) as it is.
pub fn step_up(ui_scale: f32, window: egui::Vec2) -> f32 {
    let cap = applied_zoom(SCALE_RANGE.1, window);
    (ui_scale + SCALE_STEP).min(cap).max(ui_scale)
}

/// The text size after one `A-`: one step below the zoom on screen, so every click shows.
pub fn step_down(ui_scale: f32, window: egui::Vec2) -> f32 {
    (applied_zoom(ui_scale, window) - SCALE_STEP).max(SCALE_RANGE.0)
}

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
        modern.ui_scale = step_up(modern.ui_scale, window_size(ctx));
    }
    if command && minus {
        modern.ui_scale = step_down(modern.ui_scale, window_size(ctx));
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
    #[test]
    fn a_large_text_size_applies_as_far_as_the_window_allows() {
        let window = egui::vec2;
        let at = super::applied_zoom;
        assert_eq!(at(2.5, window(2000.0, 1400.0)), 2.5);
        assert_eq!(at(3.0, window(1440.0, 1560.0)), 2.0, "width limits");
        assert_eq!(at(3.0, window(2160.0, 780.0)), 1.5, "height limits");
        assert_eq!(
            at(2.0, window(720.0, 520.0)),
            1.4,
            "the former sizes always apply"
        );
        assert_eq!(at(1.2, window(720.0, 520.0)), 1.2);
        assert_eq!(at(9.0, window(9000.0, 9000.0)), 3.0);
    }

    use super::*;

    #[test]
    fn every_a_minus_shows_and_a_plus_stops_at_the_window_cap() {
        // 1440 x 1040 allows 200 %.
        let window = egui::vec2(1440.0, 1040.0);
        assert!((step_down(3.0, window) - (2.0 - SCALE_STEP)).abs() < 1e-5);
        assert!((step_up(1.96, window) - 2.0).abs() < 1e-5);
        assert_eq!(step_up(2.0, window), 2.0, "nothing accumulates");
        assert_eq!(step_up(3.0, window), 3.0, "a larger stored size stays");
        assert!((step_down(1.0, window) - 0.92).abs() < 1e-5);
        assert_eq!(step_down(SCALE_RANGE.0, window), SCALE_RANGE.0);
    }

    #[test]
    fn ctrl_minus_steps_from_the_zoom_on_screen() {
        let ctx = egui::Context::default();
        let mut modern = ModernUiState::new(true);
        modern.app_shortcuts = true;
        modern.ui_scale = 3.0;
        let state = Stage4PanelState::default();
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1440.0, 1040.0),
            )),
            events: vec![egui::Event::Key {
                key: egui::Key::Minus,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            }],
            modifiers: egui::Modifiers::COMMAND,
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| handle(ctx, &state, &mut modern, true));
        assert!((modern.ui_scale - 1.92).abs() < 1e-5, "{}", modern.ui_scale);
    }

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
