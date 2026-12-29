//! Auto-opening First-Run Quick Setup Wizard overlay (Firmware, Sound Bank, Audio/MIDI).

use super::{apply_firmware_path, apply_primary_bank_path, firmware_hint, paint_backdrop};
use crate::audio::{audio_devices, AudioHandle};
use crate::library::BackupLibraryState;
use crate::modern_ui::components::text_field;
use crate::modern_ui::state::{ModernUiState, PickTarget};
use crate::modern_ui::theme::tokens;
use crate::modern_ui::theme::{self, accent_fx, accent_piano, dim_accent, text_muted};
use crate::modern_ui::widgets::{close_icon_button, gradient_primary_button, m1_badge};
use crate::os_update_panel::OsUpdatePanel;
use egui::{Stroke, Ui, Vec2};
use std::path::Path;

/// Width of the wizard's path fields.
const PATH_FIELD_W: f32 = 240.0;
/// Hint of the library field. It has to fit the field: a test measures it.
const LIBRARY_HINT: &str = "Paste or drop a sound library...";

pub fn render_setup_wizard(
    ctx: &egui::Context,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    library: &mut BackupLibraryState,
    os_update: &mut OsUpdatePanel,
) {
    if !modern.setup_wizard_open {
        return;
    }
    let fw_ok = os_update.is_loaded();
    let bank_ok = library.archive.is_some();
    if paint_backdrop(ctx, "modern_setup_bg", 210, fw_ok) {
        modern.setup_wizard_open = false;
        return;
    }

    let now = ctx.input(|i| i.time);
    let mut open = modern.setup_wizard_open;
    egui::Window::new("Welcome to ND Matrix 1")
        .id(egui::Id::new("modern_setup_wizard"))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .default_size(Vec2::new(620.0, 380.0))
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                m1_badge(ui, 24.0);
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("Welcome to ND Matrix 1").size(13.0).strong());
                    ui.label(
                        egui::RichText::new(
                            "One-time setup · Saved automatically for future launches",
                        )
                        .size(9.5)
                        .color(text_muted()),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // The one close control of a dialog; "Skip for now" below leaves
                    // the same way, so it needs no firmware either.
                    if close_icon_button(ui).clicked() {
                        open = false;
                    }
                });
            });
            ui.separator();

            // Unified Drag & Drop hint
            egui::Frame::NONE
                .fill(dim_accent(accent_piano(), 16))
                .stroke(Stroke::new(1.0_f32, dim_accent(accent_piano(), 110)))
                .corner_radius(crate::modern_ui::theme::corner(7))
                .inner_margin(egui::Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new(
                                "Drop your Firmware updater (.exe/.dmg/.bin) or a sound library anywhere on this window",
                            )
                            .size(10.5)
                            .strong()
                            .color(accent_piano()),
                        );
                        ui.label(
                            egui::RichText::new(
                                "ND Matrix 1 auto-detects each file and remembers it on future launches.",
                            )
                            .size(9.5)
                            .color(theme::text_secondary()),
                        );
                    });
                });

            ui.add_space(6.0);

            // Step 1: Firmware (Required)
            let pick_busy = modern.is_file_pick_open();
            step_card(ui, "1", fw_ok, |ui| {
                ui.label(
                    egui::RichText::new(if fw_ok {
                        "1. Firmware / OS Updater  [Loaded]"
                    } else {
                        "1. Load Firmware / OS Updater  [Required]"
                    })
                    .size(11.0)
                    .strong(),
                );
                ui.label(
                    egui::RichText::new(
                        "Required for Organ, Piano, Synth & Effects DSP tables. Extracted locally.",
                    )
                    .size(9.5)
                    .color(theme::text_secondary()),
                );
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let fw_edit = ui.add(
                        text_field(egui::TextEdit::singleline(&mut modern.firmware_path_input)
                            .hint_text(firmware_hint(os_update))
                            .desired_width(PATH_FIELD_W)),
                    );
                    let mut load_fw =
                        fw_edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let mut paste_fw = false;
                    fw_edit.context_menu(|ui| {
                        if ui.button("Paste path").clicked() {
                            paste_fw = true;
                            ui.close_menu();
                        }
                    });
                    if secondary_setup_btn(ui, "Paste", 52.0).clicked() {
                        paste_fw = true;
                    }
                    if paste_fw {
                        if let Some(msg) = paste_into_input(&mut modern.firmware_path_input) {
                            modern.show_toast(msg, now);
                        }
                    }
                    #[cfg(feature = "picker")]
                    ui.add_enabled_ui(!pick_busy, |ui| {
                        let lbl = if pick_busy {
                            "Opening..."
                        } else {
                            "Select File..."
                        };
                        if gradient_primary_button(ui, lbl, 102.0, tokens::BUTTON_HEIGHT).clicked() {
                            modern.start_file_pick(PickTarget::Firmware);
                        }
                    });
                    if secondary_setup_btn(ui, "Load", 56.0).clicked() {
                        load_fw = true;
                    }
                    if load_fw {
                        let p = modern.firmware_path_input.clone();
                        apply_firmware_path(&p, modern, os_update, now);
                    }
                });
                if let Some(msg) = os_update.message() {
                    let color = if fw_ok {
                        accent_fx()
                    } else {
                        theme::text_secondary()
                    };
                    ui.label(egui::RichText::new(msg).size(9.5).color(color));
                }
            });

            // Step 2: Sound Bank (.ns4b)
            step_card(ui, "2", bank_ok, |ui| {
                ui.label(
                    egui::RichText::new(if bank_ok {
                        "2. Sound Library  [Loaded]"
                    } else {
                        "2. Load Sound Library  [Recommended]"
                    })
                    .size(11.0)
                    .strong(),
                );
                ui.label(
                    egui::RichText::new(
                        "Unlocks Piano samples, Sample Synth & Factory Programs.",
                    )
                    .size(9.5)
                    .color(theme::text_secondary()),
                );
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let bank_edit = ui.add(
                        text_field(egui::TextEdit::singleline(&mut modern.bank_path_input)
                            .hint_text(LIBRARY_HINT)
                            .desired_width(PATH_FIELD_W)),
                    );
                    let mut load_bank =
                        bank_edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let mut paste_bank = false;
                    bank_edit.context_menu(|ui| {
                        if ui.button("Paste path").clicked() {
                            paste_bank = true;
                            ui.close_menu();
                        }
                    });
                    if secondary_setup_btn(ui, "Paste", 52.0).clicked() {
                        paste_bank = true;
                    }
                    if paste_bank {
                        if let Some(msg) = paste_into_input(&mut modern.bank_path_input) {
                            modern.show_toast(msg, now);
                        }
                    }
                    #[cfg(feature = "picker")]
                    if ui
                        .add_enabled(
                            !pick_busy,
                            egui::Button::new(
                                egui::RichText::new(if pick_busy {
                                    "Opening..."
                                } else {
                                    "Select Sounds..."
                                })
                                .size(10.5)
                                .color(theme::text_primary()),
                            )
                            .min_size(Vec2::new(102.0, tokens::BUTTON_HEIGHT))
                            .fill(theme::bg_surface_2())
                            .stroke(Stroke::new(1.0_f32, theme::border_strong()))
                            .corner_radius(crate::modern_ui::theme::corner(5)),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(crate::file_picker::select_sounds_help())
                        .clicked()
                    {
                        modern.start_file_pick(PickTarget::PrimaryBank);
                    }
                    if secondary_setup_btn(ui, "Load", 56.0).clicked() {
                        load_bank = true;
                    }
                    if load_bank {
                        let cleaned = crate::clipboard::clean_pasted_path(&modern.bank_path_input);
                        apply_primary_bank_path(Path::new(&cleaned), modern, library, now);
                    }
                });
            });

            // Step 3: Independent Audio Output Device (#739)
            step_card(ui, "3", audio_ok(audio.audio_devices()), |ui| {
                ui.label(
                    egui::RichText::new("3. Audio Output Device  [Independent of OS Default]")
                        .size(11.0)
                        .strong(),
                );
                if let Some(devs) = audio.audio_devices() {
                    if let Some(chosen) =
                        audio_devices::show_selector(ui, "wizard_audio_dev", devs)
                    {
                        modern.show_toast(format!("Audio output set to {chosen}"), now);
                    }
                } else {
                    ui.label(
                        egui::RichText::new("Managed by DAW host (plugin mode).")
                            .size(9.5)
                            .color(theme::text_secondary()),
                    );
                }
            });

            ui.separator();
            ui.horizontal(|ui| {
                // no frame: only a point of padding, so its words start at the cards' left edge
                ui.spacing_mut().button_padding.x = 1.0;
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("Skip for now")
                                .size(10.5)
                                .color(text_muted()),
                        )
                        .fill(egui::Color32::TRANSPARENT)
                        .stroke(Stroke::NONE)
                        .min_size(Vec2::new(0.0, tokens::BUTTON_HEIGHT)),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    open = false;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_enabled_ui(fw_ok, |ui| {
                        if gradient_primary_button(ui, "Start Playing", 120.0, tokens::BUTTON_HEIGHT).clicked() {
                            open = false;
                        }
                    });
                });
            });
        });
    modern.setup_wizard_open = open;
}

fn secondary_setup_btn(ui: &mut Ui, label: &str, width: f32) -> egui::Response {
    ui.add_sized(
        [width, tokens::BUTTON_HEIGHT],
        egui::Button::new(
            egui::RichText::new(label)
                .size(10.5)
                .color(theme::text_primary()),
        )
        .fill(theme::bg_surface_2())
        .stroke(Stroke::new(1.0_f32, theme::border_strong()))
        .corner_radius(crate::modern_ui::theme::corner(5)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(super) fn paste_into_input(target: &mut String) -> Option<&'static str> {
    if let Some(raw) = crate::clipboard::read_text() {
        let cleaned = crate::clipboard::clean_pasted_path(&raw);
        if cleaned.is_empty() {
            Some("Clipboard has no file path")
        } else {
            *target = cleaned;
            None
        }
    } else {
        Some("Clipboard has no text")
    }
}

/// The audio step is done unless the output reported an error. A handle with no device list (the
/// plugin, whose host owns the audio) counts as done.
fn audio_ok(devices: Option<&audio_devices::AudioDevices>) -> bool {
    devices.is_none_or(|d| d.snapshot().status.is_empty())
}

fn step_card(ui: &mut Ui, num: &str, done: bool, body: impl FnOnce(&mut Ui)) {
    let border = if done {
        dim_accent(accent_fx(), 140)
    } else {
        theme::border_subtle()
    };
    egui::Frame::NONE
        .fill(theme::bg_inset())
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(crate::modern_ui::theme::corner(8))
        .inner_margin(egui::Margin::symmetric(10, 9))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_top(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::hover());
                let c = rect.center();
                let (bg, fg, txt) = if done {
                    (dim_accent(accent_fx(), 45), accent_fx(), "OK")
                } else {
                    (theme::bg_surface_2(), theme::text_secondary(), num)
                };
                ui.painter().circle(
                    c,
                    11.5,
                    bg,
                    Stroke::new(
                        1.2_f32,
                        if done {
                            accent_fx()
                        } else {
                            theme::border_subtle()
                        },
                    ),
                );
                ui.painter().text(
                    c,
                    egui::Align2::CENTER_CENTER,
                    txt,
                    egui::FontId::proportional(if done { 8.5 } else { 11.0 }),
                    fg,
                );
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    body(ui);
                });
            });
        });
    ui.add_space(5.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_library_hint_fits_its_field() {
        let ctx = egui::Context::default();
        let mut width = 0.0;
        let _ = ctx.run(Default::default(), |ctx| {
            crate::modern_ui::apply_modern_visuals(ctx);
        });
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let font = egui::TextStyle::Body.resolve(ui.style());
                let galley =
                    ui.painter()
                        .layout_no_wrap(LIBRARY_HINT.into(), font, egui::Color32::WHITE);
                width = galley.size().x;
            });
        });
        // the field's own horizontal margin
        let room = PATH_FIELD_W - 2.0 * 10.0;
        assert!(width <= room, "{width} > {room}");
    }

    #[test]
    fn the_audio_step_is_not_done_while_the_output_reports_an_error() {
        let (devices, worker) = audio_devices::audio_devices();
        assert!(audio_ok(Some(&devices)) && audio_ok(None));
        worker.publish(
            Vec::new(),
            Default::default(),
            None,
            "Failed to get output config".into(),
        );
        assert!(!audio_ok(Some(&devices)));
    }

    #[test]
    fn setup_wizard_renders_cleanly() {
        let ctx = egui::Context::default();
        let (audio, _rx) = AudioHandle::new();
        let mut modern = ModernUiState::new(false);
        let mut library = BackupLibraryState::new();
        let mut os_update = OsUpdatePanel::new(None, None);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            render_setup_wizard(ctx, &mut modern, &audio, &mut library, &mut os_update);
        });
    }
}
