//! The ribbon under the top bar: morph sources, then Live, Scene, Split and Transpose.

use crate::audio::{AudioCommand, AudioHandle, ProgramEdit};
use crate::modern_ui::shell::morph_clipboard;
use crate::modern_ui::theme::tokens;
use crate::modern_ui::theme::{self, accent_organ, accent_piano, accent_warn, text_muted};
use crate::modern_ui::widgets::{chip_button, morph_capsule_pill};
use crate::modern_ui::ModernUiState;
use crate::panel::Stage4PanelState;
use egui::{Color32, Stroke, Ui, Vec2};
use nord_core::morph::MorphSource;

/// Width of the ribbon's right-hand group (SOLO to Transpose), a little over its painted size.
const RIBBON_RIGHT_GROUP_W: f32 = 430.0;

/// Morph ribbon levels in `Telemetry::morph` order (wheel, pedal, aftertouch). The engine's
/// values, so hardware MIDI moves the pills; the UI values when no engine publishes.
fn morph_levels(t: Option<&nord_core::engine::Telemetry>, wheel: f32, at: f32) -> [f32; 3] {
    t.map_or([wheel, 0.0, at], |t| t.morph)
}

pub(in crate::modern_ui) fn render_morph_ribbon(
    ui: &mut Ui,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
) {
    ui.horizontal_wrapped(|ui| {
        ui.set_row_height(tokens::BAR_HEIGHT);
        morph_group(ui, state, modern, audio);

        // LIVE, Scene, Split and Transpose are laid out from the right edge: on their own row
        // when the rest of this one cannot hold them.
        if ui.available_size_before_wrap().x < RIBBON_RIGHT_GROUP_W {
            ui.end_row();
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            performance_group(ui, state, modern, audio)
        });
    });
}

/// Source of pill `idx` (`ModernUiState::morph_assign_source`).
fn source(idx: u8) -> MorphSource {
    match idx {
        0 => MorphSource::ModWheel,
        1 => MorphSource::Aftertouch,
        _ => MorphSource::ControlPedal,
    }
}

/// MORPH, the three source pills and CLEAR.
fn morph_group(
    ui: &mut Ui,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
) {
    ui.label(
        egui::RichText::new("MORPH")
            .size(8.5)
            .strong()
            .color(text_muted()),
    );
    let levels = morph_levels(
        audio.telemetry().latest().get(),
        state.mod_wheel,
        modern.aftertouch,
    );
    for (idx, lbl, lvl) in [
        (0u8, "Mod Wheel", levels[0]),
        (1u8, "Aftertouch", levels[2]),
        (2u8, "Ctrl Pedal", levels[1]),
    ] {
        let active = modern.morph_assign_source == Some(idx);
        let pill = morph_capsule_pill(ui, lbl, active || lvl > 0.05, active, lvl).on_hover_text(
            format!("Morph Assign: {lbl} (click to highlight morph targets)"),
        );
        morph_clipboard::menu(&pill, source(idx), state, modern, audio);
        if pill.clicked() {
            modern.morph_assign_source = if active { None } else { Some(idx) };
            state.morph_wheel_active = modern.morph_assign_source == Some(0);
            state.morph_at_active = modern.morph_assign_source == Some(1);
            state.morph_ctrl_active = modern.morph_assign_source == Some(2);
        }
    }
    if chip_button(ui, "CLEAR", false, accent_warn())
        .on_hover_text("Clear morph assignments")
        .clicked()
    {
        if let Some(src_idx) = modern.morph_assign_source {
            let src = source(src_idx);
            audio.send_command(AudioCommand::Program(ProgramEdit::ClearMorph(src)));
        }
        modern.morph_assign_source = None;
        state.morph_wheel_active = false;
        state.morph_at_active = false;
        state.morph_ctrl_active = false;
    }
}

/// Transpose, Split, Scene, Live and Solo, laid out right to left.
fn performance_group(
    ui: &mut Ui,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
) {
    // Grouped Transpose pill [ -  0 st  + ] (matches HTML)
    egui::Frame::NONE
        .fill(theme::bg_inset())
        .stroke(Stroke::new(1.0_f32, theme::border_subtle()))
        .corner_radius(crate::modern_ui::theme::corner(6))
        .inner_margin(egui::Margin::symmetric(4, 2))
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(72.0, 18.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let (m_rect, m_resp) =
                        ui.allocate_exact_size(Vec2::new(16.0, 18.0), egui::Sense::click());
                    ui.painter().text(
                        m_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "-",
                        egui::FontId::proportional(11.0),
                        if m_resp.hovered() {
                            theme::text_primary()
                        } else {
                            theme::text_secondary()
                        },
                    );
                    if m_resp
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("Transpose down 1 semitone")
                        .clicked()
                    {
                        modern.transpose = (modern.transpose - 1).clamp(-6, 6);
                        audio.send_command(AudioCommand::Program(ProgramEdit::Transpose(
                            modern.transpose,
                        )));
                    }
                    let (lbl_rect, _) =
                        ui.allocate_exact_size(Vec2::new(36.0, 18.0), egui::Sense::hover());
                    ui.painter().text(
                        lbl_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("{:+} st", modern.transpose + state.program_transpose),
                        egui::FontId::monospace(10.0),
                        theme::text_primary(),
                    );
                    let (p_rect, p_resp) =
                        ui.allocate_exact_size(Vec2::new(16.0, 18.0), egui::Sense::click());
                    ui.painter().text(
                        p_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "+",
                        egui::FontId::proportional(11.0),
                        if p_resp.hovered() {
                            theme::text_primary()
                        } else {
                            theme::text_secondary()
                        },
                    );
                    if p_resp
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("Transpose up 1 semitone")
                        .clicked()
                    {
                        modern.transpose = (modern.transpose + 1).clamp(-6, 6);
                        audio.send_command(AudioCommand::Program(ProgramEdit::Transpose(
                            modern.transpose,
                        )));
                    }
                },
            );
        });
    ui.label(
        egui::RichText::new("TRANSP")
            .size(9.0)
            .strong()
            .color(text_muted()),
    );

    // Split
    // Toggles SPLIT ON only: the split points of the program (notes, flags, crossfades) are
    // the panel's `program_ui.split` and go out unchanged.
    let label = state.program_ui.split.chip_label();
    if chip_button(ui, &label, state.split_active, accent_piano())
        .on_hover_text("Toggle the keyboard split (points are set on the Split screen)")
        .clicked()
    {
        let cfg = state.program_ui.split.toggle_on();
        state.split_active = cfg.on;
        audio.send_command(AudioCommand::Program(ProgramEdit::Split(cfg)));
    }
    ui.label(
        egui::RichText::new("SPLIT")
            .size(9.0)
            .strong()
            .color(text_muted()),
    );

    // Segmented Scene [ I | II ] capsule matching HTML (left-to-right order)
    egui::Frame::NONE
        .fill(theme::bg_inset())
        .stroke(Stroke::new(1.0_f32, theme::border_subtle()))
        .corner_radius(crate::modern_ui::theme::corner(6))
        .inner_margin(egui::Margin::same(2))
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(42.0, 18.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    // the segments are 20x18; the theme's padding would make them higher
                    ui.spacing_mut().button_padding = egui::Vec2::ZERO;
                    for (lbl, is_ii) in [("I", false), ("II", true)] {
                        let active = modern.scene_ii == is_ii;
                        let fill = if active {
                            theme::bg_surface_3()
                        } else {
                            Color32::TRANSPARENT
                        };
                        let txt = if active {
                            theme::text_primary()
                        } else {
                            text_muted()
                        };
                        if ui
                            .add_sized(
                                [20.0, 18.0],
                                egui::Button::new(
                                    egui::RichText::new(lbl).size(10.0).strong().color(txt),
                                )
                                .fill(fill)
                                .stroke(Stroke::NONE)
                                .corner_radius(crate::modern_ui::theme::corner(4)),
                            )
                            .on_hover_text(format!("Layer Scene {lbl}"))
                            .clicked()
                        {
                            modern.show_scene(state, is_ii);
                            audio.send_command(AudioCommand::Program(ProgramEdit::LayerScene2(
                                is_ii,
                            )));
                        }
                    }
                },
            );
        });
    ui.label(
        egui::RichText::new("SCENE")
            .size(9.0)
            .strong()
            .color(text_muted()),
    );

    // Live Mode (manual p.13, p.44) is driven by the Program bay of the classic panel
    // (slots live in the user library); the Modern UI has no path to it yet (OQ66).
    ui.add_enabled_ui(false, |ui| {
        chip_button(ui, "LIVE", false, accent_organ())
            .on_disabled_hover_text("Live Mode is not available in the Modern UI yet (OQ66)");
    });

    crate::modern_ui::layer_solo::chip(ui, state, modern, audio);
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_morph_pills_show_the_engine_control_pedal() {
        let t = nord_core::engine::Telemetry {
            morph: [0.1, 0.8, 0.3],
            ..Default::default()
        };
        assert_eq!(super::morph_levels(Some(&t), 0.5, 0.6), [0.1, 0.8, 0.3]);
        assert_eq!(super::morph_levels(None, 0.5, 0.6), [0.5, 0.0, 0.6]);
    }
}
