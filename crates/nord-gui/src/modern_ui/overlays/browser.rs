//! In-window Preset Browser overlay (Programs, Organ, Piano, Synth, User Presets).

use super::paint_backdrop;
use crate::audio::{AudioCommand, AudioHandle};
use crate::library::BackupLibraryState;
use crate::modern_ui::state::{BrowserScope, ModernUiState};
use crate::modern_ui::theme::{
    ACCENT_GOLD, ACCENT_PIANO, ACCENT_SYNTH, TEXT_MUTED, TEXT_SECONDARY,
};
use crate::modern_ui::widgets::chip_button;
use crate::panel::Stage4PanelState;
use egui::Vec2;

/// Renders the In-Window Preset Browser (Kontakt / Serum 2 style).
pub fn render_preset_browser(
    ctx: &egui::Context,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    library: &mut BackupLibraryState,
) {
    if !modern.browser_open {
        return;
    }
    if paint_backdrop(ctx, "modern_browser_bg", 175, true) {
        modern.browser_open = false;
        return;
    }

    let now = ctx.input(|i| i.time);
    let mut keep_open = modern.browser_open;
    egui::Window::new("ND Matrix 1 — Preset Browser")
        .id(egui::Id::new("modern_preset_browser"))
        .title_bar(false)
        .collapsible(false)
        .resizable(true)
        .default_size(Vec2::new(880.0, 500.0))
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.set_min_size(Vec2::new(820.0, 420.0));
            // Top bar: Scope tabs, Search, Favorites, +New, Close
            ui.horizontal(|ui| {
                for (lbl, sc) in [
                    ("All Programs", BrowserScope::All),
                    ("Organ", BrowserScope::Organ),
                    ("Piano", BrowserScope::Piano),
                    ("Synth", BrowserScope::Synth),
                ] {
                    if chip_button(ui, lbl, modern.browser_scope == sc, ACCENT_PIANO).clicked() {
                        modern.browser_scope = sc;
                    }
                }
                ui.add(
                    egui::TextEdit::singleline(&mut modern.browser_query)
                        .hint_text("Search presets, pianos, or samples...")
                        .margin(egui::Margin::symmetric(10, 6))
                        .desired_width(240.0),
                );
                if chip_button(ui, "* Favorites", modern.browser_fav_only, ACCENT_GOLD).clicked() {
                    modern.browser_fav_only = !modern.browser_fav_only;
                }
                if ui.button("+ New").clicked() {
                    modern.browser_open = false;
                    modern.save_modal_open = true;
                    modern.save_name = "Init Program".to_string();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("X").clicked() {
                        keep_open = false;
                    }
                });
            });
            ui.separator();

            // Multi-column results
            let query = modern.browser_query.trim().to_ascii_lowercase();
            let mut load_program: Option<String> = None;
            let mut load_piano: Option<String> = None;
            let mut load_sample: Option<String> = None;
            let mut load_user_idx: Option<usize> = None;
            let mut toggle_fav_key: Option<String> = None;
            let mut select_key: Option<String> = None;

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .min_scrolled_height(330.0)
                .max_height(360.0)
                .show(ui, |ui| {
                    // User Presets
                    if !modern.user_presets.is_empty() {
                        ui.label(
                            egui::RichText::new("USER LIBRARY")
                                .size(9.0)
                                .strong()
                                .color(ACCENT_PIANO),
                        );
                        for (idx, up) in modern.user_presets.iter().enumerate() {
                            if !query.is_empty()
                                && !up.name.to_ascii_lowercase().contains(&query)
                                && !up.id.to_ascii_lowercase().contains(&query)
                            {
                                continue;
                            }
                            let is_fav = modern.favorites.contains(&up.id);
                            if modern.browser_fav_only && !is_fav {
                                continue;
                            }
                            ui.horizontal(|ui| {
                                let star = if is_fav { "*" } else { "o" };
                                if ui
                                    .add(
                                        egui::Button::new(
                                            egui::RichText::new(star).color(if is_fav {
                                                ACCENT_GOLD
                                            } else {
                                                TEXT_MUTED
                                            }),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    toggle_fav_key = Some(up.id.clone());
                                }
                                let sel = modern.browser_selected.as_deref() == Some(&up.id);
                                if ui
                                    .selectable_label(
                                        sel,
                                        format!("{}   {}   [{}]", up.id, up.name, up.category),
                                    )
                                    .clicked()
                                {
                                    select_key = Some(up.id.clone());
                                    load_user_idx = Some(idx);
                                }
                            });
                        }
                        ui.separator();
                    }

                    // Archive Programs / Pianos / Samples from BackupLibraryState
                    match modern.browser_scope {
                        BrowserScope::All | BrowserScope::Organ => {
                            ui.label(
                                egui::RichText::new(format!(
                                    "ARCHIVE PROGRAMS ({})",
                                    library.programs.len()
                                ))
                                .size(9.0)
                                .strong()
                                .color(TEXT_MUTED),
                            );
                            if library.programs.is_empty() {
                                ui.label(
                                    egui::RichText::new(
                                        "No .ns4b Sound Bank loaded yet. Open Setup to load factory & user programs.",
                                    )
                                    .size(10.0)
                                    .color(TEXT_SECONDARY),
                                );
                            }
                            for entry in &library.programs {
                                if !query.is_empty()
                                    && !entry.to_ascii_lowercase().contains(&query)
                                {
                                    continue;
                                }
                                let is_fav = modern.favorites.contains(entry);
                                if modern.browser_fav_only && !is_fav {
                                    continue;
                                }
                                ui.horizontal(|ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                egui::RichText::new(if is_fav { "*" } else { "o" })
                                                    .color(if is_fav {
                                                        ACCENT_GOLD
                                                    } else {
                                                        TEXT_MUTED
                                                    }),
                                            )
                                            .frame(false),
                                        )
                                        .clicked()
                                    {
                                        modern.toggle_favorite(entry);
                                    }
                                    let sel = modern.browser_selected.as_deref() == Some(entry);
                                    if ui.selectable_label(sel, entry).clicked() {
                                        modern.browser_selected = Some(entry.clone());
                                        load_program = Some(entry.clone());
                                    }
                                });
                            }
                        }
                        BrowserScope::Piano => {
                            ui.label(
                                egui::RichText::new(format!(
                                    "PIANO LIBRARY ({})",
                                    library.pianos.len()
                                ))
                                .size(9.0)
                                .strong()
                                .color(ACCENT_PIANO),
                            );
                            for entry in &library.pianos {
                                if !query.is_empty()
                                    && !entry.to_ascii_lowercase().contains(&query)
                                {
                                    continue;
                                }
                                if ui.selectable_label(false, entry).clicked() {
                                    load_piano = Some(entry.clone());
                                }
                            }
                        }
                        BrowserScope::Synth => {
                            ui.label(
                                egui::RichText::new(format!(
                                    "SYNTH SAMPLES ({})",
                                    library.samples.len()
                                ))
                                .size(9.0)
                                .strong()
                                .color(ACCENT_SYNTH),
                            );
                            for entry in &library.samples {
                                if !query.is_empty()
                                    && !entry.to_ascii_lowercase().contains(&query)
                                {
                                    continue;
                                }
                                if ui.selectable_label(false, entry).clicked() {
                                    load_sample = Some(entry.clone());
                                }
                            }
                        }
                    }
                });

            if let Some(k) = toggle_fav_key {
                modern.toggle_favorite(&k);
            }
            if let Some(k) = select_key {
                modern.browser_selected = Some(k);
            }
            if let Some(idx) = load_user_idx {
                let up = modern.user_presets[idx].clone();
                state.prog_id = up.id.clone();
                state.prog_title = up.name.clone();
                state.organ_drawbars = up.drawbars;
                state.synth_cutoff = up.synth_cutoff;
                state.synth_resonance = up.synth_res;
                audio.send_command(AudioCommand::SetDrawbars(state.organ_drawbars));
                audio.send_command(AudioCommand::SetSynthCutoff(state.synth_cutoff));
                audio.send_command(AudioCommand::SetSynthResonance(state.synth_resonance));
                modern.dirty = false;
                modern.show_toast(format!("Loaded {} · {}", up.id, up.name), now);
                if !modern.browser_keep_open {
                    keep_open = false;
                }
            }
            if let Some(entry) = load_program {
                library.load_program_entry(&entry, state, audio);
                modern.dirty = false;
                modern.show_toast(format!("Loaded program {entry}"), now);
                if !modern.browser_keep_open {
                    keep_open = false;
                }
            }
            if let Some(entry) = load_piano {
                library.request_piano_entry(&entry);
                modern.show_toast(format!("Loading piano {entry}..."), now);
                if !modern.browser_keep_open {
                    keep_open = false;
                }
            }
            if let Some(entry) = load_sample {
                library.request_sample_entry(&entry);
                modern.show_toast(format!("Loading synth sample {entry}..."), now);
                if !modern.browser_keep_open {
                    keep_open = false;
                }
            }

            ui.separator();
            ui.horizontal(|ui| {
                ui.checkbox(&mut modern.browser_keep_open, "Keep open while auditioning");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Close").clicked() {
                        keep_open = false;
                    }
                });
            });
        });
    modern.browser_open = keep_open;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_browser_renders_cleanly() {
        let ctx = egui::Context::default();
        let (audio, _rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        modern.browser_open = true;
        let mut library = BackupLibraryState::new();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            render_preset_browser(ctx, &mut state, &mut modern, &audio, &mut library);
        });
    }
}
