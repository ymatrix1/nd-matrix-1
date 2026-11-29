//! In-window Save / Create Preset modal overlay.

use super::paint_backdrop;
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::theme::{ACCENT_PIANO, TEXT_MUTED};
use crate::panel::Stage4PanelState;
use egui::{Color32, Vec2};

pub fn render_save_modal(
    ctx: &egui::Context,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
) {
    if !modern.save_modal_open {
        return;
    }
    if paint_backdrop(ctx, "modern_save_bg", 175, true) {
        modern.save_modal_open = false;
        return;
    }
    let now = ctx.input(|i| i.time);
    let mut open = modern.save_modal_open;
    egui::Window::new("Save / Create Preset")
        .id(egui::Id::new("modern_save_modal"))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .default_size(Vec2::new(430.0, 260.0))
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Save / Create Preset")
                        .size(12.5)
                        .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("X").clicked() {
                        open = false;
                    }
                });
            });
            ui.separator();
            ui.label(
                egui::RichText::new("PRESET NAME")
                    .size(8.5)
                    .strong()
                    .color(TEXT_MUTED),
            );
            ui.add(
                egui::TextEdit::singleline(&mut modern.save_name)
                    .hint_text("e.g. Velvet Grand & Analog Pad")
                    .desired_width(f32::INFINITY),
            );
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("BANK")
                            .size(8.5)
                            .strong()
                            .color(TEXT_MUTED),
                    );
                    egui::ComboBox::from_id_salt("modern_save_bank")
                        .width(180.0)
                        .selected_text(&modern.save_bank)
                        .show_ui(ui, |ui| {
                            for b in [
                                "User Library",
                                "Bank A · Stage",
                                "Bank B · Electric",
                                "Bank C · Synth",
                            ] {
                                ui.selectable_value(&mut modern.save_bank, b.to_string(), b);
                            }
                        });
                });
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("CATEGORY")
                            .size(8.5)
                            .strong()
                            .color(TEXT_MUTED),
                    );
                    egui::ComboBox::from_id_salt("modern_save_cat")
                        .width(180.0)
                        .selected_text(&modern.save_category)
                        .show_ui(ui, |ui| {
                            for c in [
                                "Split / Layer",
                                "Acoustic Piano",
                                "Electric Piano",
                                "B3 Organ",
                                "Synth Pad",
                                "Bass",
                            ] {
                                ui.selectable_value(&mut modern.save_category, c.to_string(), c);
                            }
                        });
                });
            });
            ui.label(
                egui::RichText::new("NOTES")
                    .size(8.5)
                    .strong()
                    .color(TEXT_MUTED),
            );
            ui.add(
                egui::TextEdit::multiline(&mut modern.save_notes)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            );
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    open = false;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("Save as New Preset")
                                    .strong()
                                    .color(Color32::from_rgb(9, 11, 16)),
                            )
                            .fill(ACCENT_PIANO),
                        )
                        .clicked()
                    {
                        let id = modern.save_new_user_preset(
                            state.organ_drawbars,
                            state.synth_cutoff,
                            state.synth_resonance,
                        );
                        state.prog_id = id.clone();
                        state.prog_title = modern.user_presets[0].name.clone();
                        modern.show_toast(format!("Saved new preset {id}"), now);
                        open = false;
                    }
                });
            });
        });
    modern.save_modal_open = open;
}

/// Renders the 10-Section Settings Sidebar (Library & Firmware, Audio #739, System, Sound,
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_modal_renders_cleanly() {
        let ctx = egui::Context::default();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        modern.save_modal_open = true;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            render_save_modal(ctx, &mut state, &mut modern);
        });
    }
}
