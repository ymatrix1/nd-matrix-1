//! In-window Save / Create Preset modal overlay.

use super::{memory_protect, paint_backdrop};
use crate::audio::AudioHandle;
use crate::library::BackupLibraryState;
use crate::modern_ui::components::text_field;
use crate::modern_ui::program_store;
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::theme::tokens;
use crate::modern_ui::theme::{self, accent_piano, text_muted};
use crate::modern_ui::widgets::{close_icon_button, gradient_primary_button, modern_select};
use crate::panel::Stage4PanelState;
use egui::{Stroke, Vec2};

/// The primary button of the window, `true` when it should store. While Memory Protect blocks
/// it, it is flat grey, says why on hover and opens the dialog instead.
fn store_button(ui: &mut egui::Ui, blocked: bool, label: &str, width: f32, height: f32) -> bool {
    if !blocked {
        return gradient_primary_button(ui, label, width, height).clicked();
    }
    let button = egui::Button::new(egui::RichText::new(label).size(10.5).color(text_muted()))
        .fill(theme::bg_surface_2())
        .stroke(Stroke::new(1.0_f32, theme::border_subtle()))
        .corner_radius(crate::modern_ui::theme::corner(5))
        .min_size(Vec2::new(width, height));
    let response = ui
        .add(button)
        .on_hover_text(program_store::PROTECTED)
        .on_hover_cursor(egui::CursorIcon::NotAllowed);
    if response.clicked() {
        memory_protect::request(ui.ctx());
    }
    false
}

pub fn render_save_modal(
    ctx: &egui::Context,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    library: &BackupLibraryState,
) {
    // Runs every frame, open or not, before the footer toast is painted.
    super::show_program_message(state, modern, ctx.input(|i| i.time));
    program_store::poll(modern, ctx.input(|i| i.time));
    memory_protect::show(ctx, modern);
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
        .default_size(Vec2::new(430.0, 270.0))
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let heading = if let Some(id) = &modern.save_target_id {
                    format!("Save / Edit Preset ({id})")
                } else {
                    "Save / Create Preset".to_string()
                };
                ui.label(egui::RichText::new(heading).size(12.5).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if close_icon_button(ui).clicked() {
                        open = false;
                    }
                });
            });
            ui.separator();
            ui.label(
                egui::RichText::new("PRESET NAME")
                    .size(8.5)
                    .strong()
                    .color(text_muted()),
            );
            ui.add(
                text_field(egui::TextEdit::singleline(&mut modern.save_name)
                    .hint_text("e.g. Velvet Grand & Analog Pad")

                    .desired_width(f32::INFINITY)),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("BANK")
                            .size(8.5)
                            .strong()
                            .color(text_muted()),
                    );
                    const BANKS: [&str; 4] = [
                        "User Library",
                        "Bank A · Stage",
                        "Bank B · Electric",
                        "Bank C · Synth",
                    ];
                    let mut bank_idx = BANKS
                        .iter()
                        .position(|b| *b == modern.save_bank)
                        .unwrap_or(0);
                    let opts: Vec<(&str, usize)> =
                        BANKS.iter().enumerate().map(|(i, s)| (*s, i)).collect();
                    if modern_select(
                        ui,
                        "modern_save_bank_sel",
                        &mut bank_idx,
                        &opts,
                        192.0,
                        accent_piano(),
                    ) {
                        modern.save_bank = BANKS[bank_idx].to_string();
                    }
                });
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("CATEGORY")
                            .size(8.5)
                            .strong()
                            .color(text_muted()),
                    );
                    const CATS: [&str; 6] = [
                        "Split / Layer",
                        "Acoustic Piano",
                        "Electric Piano",
                        "B3 Organ",
                        "Synth Pad",
                        "Bass",
                    ];
                    let mut cat_idx = CATS
                        .iter()
                        .position(|c| *c == modern.save_category)
                        .unwrap_or(0);
                    let opts: Vec<(&str, usize)> =
                        CATS.iter().enumerate().map(|(i, s)| (*s, i)).collect();
                    if modern_select(
                        ui,
                        "modern_save_cat_sel",
                        &mut cat_idx,
                        &opts,
                        192.0,
                        accent_piano(),
                    ) {
                        modern.save_category = CATS[cat_idx].to_string();
                    }
                });
            });
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("NOTES")
                    .size(8.5)
                    .strong()
                    .color(text_muted()),
            );
            ui.add(
                egui::TextEdit::multiline(&mut modern.save_notes)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            );
            if modern.save_target_id.is_some() {
                ui.add_space(4.0);
                ui.checkbox(
                    &mut modern.save_overwrite_sound,
                    "Overwrite saved sound with current panel",
                )
                .on_hover_text(
                    "Uncheck to rename or change bank/category/notes without replacing the preset's saved sound.",
                );
            }
            ui.separator();
            let protected = program_store::blocked(state, audio);
            if protected {
                ui.label(
                    egui::RichText::new(program_store::PROTECTED)
                        .size(10.0)
                        .color(accent_piano()),
                );
            }
            ui.horizontal(|ui| {
                if ui
                    .add_sized(
                        [76.0, tokens::BUTTON_HEIGHT],
                        egui::Button::new(
                            egui::RichText::new("Cancel")
                                .size(10.5)
                                .color(theme::text_primary()),
                        )
                        .fill(theme::bg_surface_2())
                        .stroke(Stroke::new(1.0_f32, theme::border_strong()))
                        .corner_radius(crate::modern_ui::theme::corner(5)),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    open = false;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(target_id) = modern.save_target_id.clone() {
                        let save_lbl = if modern.save_overwrite_sound {
                            format!("Overwrite {target_id}")
                        } else {
                            format!("Update {target_id}")
                        };
                        if store_button(ui, protected, &save_lbl, 126.0, tokens::BUTTON_HEIGHT) {
                            if modern.save_overwrite_sound {
                                if let Some(name) = modern.overwrite_user_preset(
                                    &target_id,
                                    state.organ_drawbars,
                                    state.synth_cutoff,
                                    state.synth_resonance,
                                ) {
                                    state.prog_id = target_id.clone();
                                    state.prog_title = name;
                                    modern.browser_selected = Some(target_id.clone());
                                    modern.show_toast(format!("Updated preset {target_id}"), now);
                                    program_store::request(modern, &target_id, state, audio, library);
                                    open = false;
                                }
                            } else if let Some(name) = modern.update_user_preset_metadata(&target_id)
                            {
                                if state.prog_id == target_id {
                                    state.prog_title = name;
                                }
                                modern.show_toast(format!("Updated preset {target_id}"), now);
                                open = false;
                            }
                        }
                        let save_new = if protected {
                            store_button(ui, true, "Save as New", 96.0, tokens::BUTTON_HEIGHT)
                        } else {
                            ui
                            .add_sized(
                                [96.0, tokens::BUTTON_HEIGHT],
                                egui::Button::new(
                                    egui::RichText::new("Save as New")
                                        .size(10.5)
                                        .color(theme::text_primary()),
                                )
                                .fill(theme::bg_surface_2())
                                .stroke(Stroke::new(1.0_f32, theme::border_strong()))
                                .corner_radius(crate::modern_ui::theme::corner(5)),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                        };
                        if save_new {
                            let id = modern.save_new_user_preset(
                                state.organ_drawbars,
                                state.synth_cutoff,
                                state.synth_resonance,
                            );
                            state.prog_id = id.clone();
                            state.prog_title = modern.user_presets[0].name.clone();
                            modern.show_toast(format!("Saved new preset {id}"), now);
                            program_store::request(modern, &id, state, audio, library);
                            open = false;
                        }
                    } else if store_button(ui, protected, "Save as New Preset", 136.0, tokens::BUTTON_HEIGHT)
                    {
                        let id = modern.save_new_user_preset(
                            state.organ_drawbars,
                            state.synth_cutoff,
                            state.synth_resonance,
                        );
                        state.prog_id = id.clone();
                        state.prog_title = modern.user_presets[0].name.clone();
                        modern.show_toast(format!("Saved new preset {id}"), now);
                        program_store::request(modern, &id, state, audio, library);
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
    use crate::modern_ui::state::SettingsTab;

    #[test]
    fn save_modal_renders_cleanly() {
        let ctx = egui::Context::default();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        modern.save_modal_open = true;
        let (audio, _rx) = AudioHandle::new();
        let library = BackupLibraryState::new();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            render_save_modal(ctx, &mut state, &mut modern, &audio, &library);
        });
        modern.save_target_id = Some("U:01".to_string());
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            render_save_modal(ctx, &mut state, &mut modern, &audio, &library);
        });
    }

    /// Draws the window, then clicks the centre of the text `label`; returns the texts painted
    /// after the click.
    fn click(
        ctx: &egui::Context,
        label: &str,
        state: &mut Stage4PanelState,
        modern: &mut ModernUiState,
        audio: &AudioHandle,
    ) -> Vec<String> {
        let library = BackupLibraryState::new();
        let mut texts: Vec<(String, egui::Pos2)> = Vec::new();
        let mut pos = egui::Pos2::ZERO;
        for frame in 0..8 {
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            let events = match frame {
                3 => vec![egui::Event::PointerMoved(pos), button(true)],
                4 => vec![button(false)],
                _ => vec![],
            };
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(900.0, 700.0),
                )),
                events,
                ..Default::default()
            };
            let out = ctx.run(raw, |ctx| {
                render_save_modal(ctx, state, modern, audio, &library);
            });
            texts = out
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) => Some((
                        t.galley.text().to_string(),
                        t.galley.rect.center() + t.pos.to_vec2(),
                    )),
                    _ => None,
                })
                .collect();
            if frame == 2 {
                pos = texts.iter().find(|(s, _)| s == label).expect(label).1;
            }
        }
        texts.into_iter().map(|(s, _)| s).collect()
    }

    #[test]
    fn memory_protect_stops_the_save_button_and_leads_to_the_switch() {
        let ctx = egui::Context::default();
        let (audio, _rx) = AudioHandle::standalone();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        modern.save_modal_open = true;
        let before = modern.user_presets.len();
        let texts = click(&ctx, "Save as New Preset", &mut state, &mut modern, &audio);
        assert!(
            texts.iter().any(|t| t == memory_protect::TITLE),
            "{texts:?}"
        );
        assert_eq!(modern.user_presets.len(), before);
        assert!(modern.save_modal_open);
        click(
            &ctx,
            memory_protect::OPEN_SETTINGS,
            &mut state,
            &mut modern,
            &audio,
        );
        assert!(modern.settings_open && !modern.save_modal_open);
        assert_eq!(modern.settings_tab, SettingsTab::System);
        assert!(
            state.program_ui.menu.memory_protect(),
            "never switched off for the user"
        );
        state.program_ui.menu.set_memory_protect(false);
        modern.save_modal_open = true;
        click(&ctx, "Save as New Preset", &mut state, &mut modern, &audio);
        assert_eq!(modern.user_presets.len(), before + 1);
    }
}
