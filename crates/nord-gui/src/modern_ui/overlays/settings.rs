//! In-window 10-Section Settings Sidebar (Audio Output #739, MIDI, Firmware/Library, 8 Menus).

use super::paint_backdrop;
#[cfg(feature = "picker")]
use super::{pick_bank_file, pick_firmware_file};
use crate::audio::{
    audio_devices, midi_ports, AudioCommand, AudioHandle, ProgramEdit, SettingsEdit,
};
use crate::library::BackupLibraryState;
use crate::modern_ui::state::{ModernUiState, SettingsTab};
use crate::modern_ui::theme::{dim_accent, ACCENT_ORGAN, ACCENT_PIANO, TEXT_MUTED, TEXT_SECONDARY};
use crate::modern_ui::widgets::{chip_button, close_icon_button};
use crate::os_update_panel::OsUpdatePanel;
use egui::{Color32, CornerRadius, Stroke, Ui, Vec2};
use nord_panel::menus::{self as panel_menus, ItemKind, Menu as PanelMenu, Value as MenuValue};
use std::path::Path;

pub fn render_settings_drawer(
    ctx: &egui::Context,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    library: &mut BackupLibraryState,
    os_update: &mut OsUpdatePanel,
) {
    if !modern.settings_open {
        return;
    }
    if paint_backdrop(ctx, "modern_settings_bg", 175, true) {
        modern.settings_open = false;
        return;
    }
    let now = ctx.input(|i| i.time);
    let mut open = modern.settings_open;
    egui::Window::new("ND Matrix 1 — Settings & Menus")
        .id(egui::Id::new("modern_settings_drawer"))
        .title_bar(false)
        .collapsible(false)
        .resizable(true)
        .default_size(Vec2::new(780.0, 470.0))
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("ND Matrix 1 — Settings & Engine Menus")
                        .size(12.0)
                        .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if close_icon_button(ui).clicked() {
                        open = false;
                    }
                    if chip_button(ui, "Guided Setup...", false, ACCENT_ORGAN).clicked() {
                        open = false;
                        modern.setup_wizard_open = true;
                    }
                });
            });
            ui.separator();

            ui.horizontal_top(|ui| {
                // Left 10-section sidebar
                ui.vertical(|ui| {
                    ui.set_width(155.0);
                    for tab in SettingsTab::ALL {
                        let active = modern.settings_tab == tab;
                        if ui
                            .add_sized(
                                [150.0, 24.0],
                                egui::Button::new(
                                    egui::RichText::new(tab.label())
                                        .size(10.5)
                                        .color(if active { ACCENT_PIANO } else { TEXT_SECONDARY }),
                                )
                                .fill(if active {
                                    dim_accent(ACCENT_PIANO, 38)
                                } else {
                                    Color32::TRANSPARENT
                                })
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(4)),
                            )
                            .clicked()
                        {
                            modern.settings_tab = tab;
                        }
                    }
                });

                ui.separator();

                // Right settings pane
                ui.vertical(|ui| {
                    ui.set_min_width(540.0);
                    match modern.settings_tab {
                        SettingsTab::Library => {
                            ui.label(
                                egui::RichText::new("FIRMWARE / OS UPDATER")
                                    .size(9.0)
                                    .strong()
                                    .color(TEXT_MUTED),
                            );
                            ui.label(os_update.summary());
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut modern.firmware_path_input)
                                        .hint_text("Path to OS updater (.exe / .dmg / .bin)")
                                        .desired_width(290.0),
                                );
                                #[cfg(feature = "picker")]
                                if ui.button("Browse...").clicked() {
                                    if let Some(p) = pick_firmware_file() {
                                        let s = p.display().to_string();
                                        modern.firmware_path_input = s.clone();
                                        os_update.use_file(&s);
                                        modern.show_toast("Firmware file selected", now);
                                    }
                                }
                                if ui.button("Use File").clicked() {
                                    let p = modern.firmware_path_input.clone();
                                    os_update.use_file(&p);
                                    modern.show_toast("Updated firmware path", now);
                                }
                            });
                            ui.separator();
                            ui.label(
                                egui::RichText::new("SOUND BANK (.ns4b)")
                                    .size(9.0)
                                    .strong()
                                    .color(TEXT_MUTED),
                            );
                            ui.label(
                                library
                                    .manifest_summary
                                    .as_deref()
                                    .unwrap_or("No .ns4b backup loaded"),
                            );
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut modern.bank_path_input)
                                        .hint_text("Path to .ns4b sound bank")
                                        .desired_width(290.0),
                                );
                                #[cfg(feature = "picker")]
                                if ui.button("Browse...").clicked() {
                                    if let Some(p) = pick_bank_file() {
                                        modern.bank_path_input = p.display().to_string();
                                        match library.open_backup_path(&p) {
                                            Ok(()) => {
                                                modern.show_toast("Sound Bank (.ns4b) loaded!", now)
                                            }
                                            Err(e) => modern.show_toast(format!("Error: {e}"), now),
                                        }
                                    }
                                }
                                if ui.button("Load Bank").clicked() {
                                    let p = modern.bank_path_input.trim().trim_matches('"');
                                    match library.open_backup_path(Path::new(p)) {
                                        Ok(()) => {
                                            modern.show_toast("Sound Bank (.ns4b) loaded!", now)
                                        }
                                        Err(e) => modern.show_toast(format!("Error: {e}"), now),
                                    }
                                }
                            });
                        }
                        SettingsTab::Audio => {
                            ui.label(
                                egui::RichText::new(
                                    "AUDIO OUTPUT DEVICE (INDEPENDENT OF SYSTEM DEFAULT · #739)",
                                )
                                .size(9.0)
                                .strong()
                                .color(ACCENT_PIANO),
                            );
                            if let Some(devs) = audio.audio_devices() {
                                if let Some(chosen) =
                                    audio_devices::show_selector(ui, "settings_audio_dev", devs)
                                {
                                    modern.show_toast(
                                        format!("Switched audio output to {chosen}"),
                                        now,
                                    );
                                }
                            } else {
                                ui.label(
                                    egui::RichText::new(
                                        "Audio device selector is active in standalone mode.",
                                    )
                                    .color(TEXT_SECONDARY),
                                );
                            }
                            ui.separator();
                            crate::audio::meter_ui::show(ui, audio.meter());
                        }
                        SettingsTab::Midi => {
                            ui.label(
                                egui::RichText::new("MIDI INPUT PORT")
                                    .size(9.0)
                                    .strong()
                                    .color(TEXT_MUTED),
                            );
                            if let Some(ports) = audio.midi_ports() {
                                midi_ports::show(ui, ports);
                            } else {
                                ui.label("Host MIDI active (plugin mode).");
                            }
                            ui.separator();
                            render_panel_menu_items(ui, PanelMenu::Midi, modern, audio);
                        }
                        SettingsTab::System => {
                            ui.label(
                                egui::RichText::new("UI SCALE & FONT SIZE")
                                    .size(10.0)
                                    .strong()
                                    .color(ACCENT_PIANO),
                            );
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::Slider::new(&mut modern.ui_scale, 0.85..=1.40)
                                        .step_by(0.05)
                                        .custom_formatter(|v, _| {
                                            format!("{}%", (v * 100.0).round() as u32)
                                        }),
                                );
                                if ui.small_button("Reset").clicked() {
                                    modern.ui_scale = 1.08;
                                }
                            });
                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new("UI MODE")
                                    .size(10.0)
                                    .strong()
                                    .color(TEXT_MUTED),
                            );
                            ui.checkbox(
                                &mut modern.use_classic_panel,
                                "Use Legacy 1:1 Hardware Panel View",
                            );
                            ui.separator();
                            render_panel_menu_items(ui, PanelMenu::System, modern, audio);
                        }
                        SettingsTab::Sound => {
                            render_panel_menu_items(ui, PanelMenu::Sound, modern, audio);
                        }
                        SettingsTab::Output => {
                            render_panel_menu_items(ui, PanelMenu::Output, modern, audio);
                        }
                        SettingsTab::Pedal => {
                            render_panel_menu_items(ui, PanelMenu::Pedal, modern, audio);
                        }
                        SettingsTab::AuxKb => {
                            render_panel_menu_items(ui, PanelMenu::AuxKb, modern, audio);
                        }
                        SettingsTab::Extern => {
                            render_panel_menu_items(ui, PanelMenu::Extern, modern, audio);
                        }
                        SettingsTab::Organize => {
                            render_panel_menu_items(ui, PanelMenu::Organize, modern, audio);
                        }
                    }
                });
            });
        });
    modern.settings_open = open;
}

/// Renders the Auto-Opening First-Run Quick Setup Wizard (locks backdrop & hides X until
fn render_panel_menu_items(
    ui: &mut Ui,
    menu: PanelMenu,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
) {
    let pages = panel_menus::pages_of(menu);
    egui::ScrollArea::vertical()
        .max_height(350.0)
        .show(ui, |ui| {
            for page in pages {
                ui.label(
                    egui::RichText::new(format!("{} (p.{})", page.title.to_uppercase(), page.page))
                        .size(8.5)
                        .strong()
                        .color(ACCENT_PIANO),
                );
                for item in page.items {
                    let cur = *modern.menu_values.entry(item.id).or_insert(item.default);
                    let mut next: Option<MenuValue> = None;
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(item.label)
                                .size(10.0)
                                .color(TEXT_SECONDARY),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            match item.kind {
                                ItemKind::Toggle => {
                                    let on = matches!(cur, MenuValue::Bool(true));
                                    if chip_button(
                                        ui,
                                        if on { "On" } else { "Off" },
                                        on,
                                        ACCENT_PIANO,
                                    )
                                    .clicked()
                                    {
                                        next = Some(MenuValue::Bool(!on));
                                    }
                                }
                                ItemKind::Enum(choices) => {
                                    let idx = match cur {
                                        MenuValue::Index(i) => {
                                            i.min(choices.len().saturating_sub(1))
                                        }
                                        _ => 0,
                                    };
                                    let shown = choices.get(idx).copied().unwrap_or("");
                                    egui::ComboBox::from_id_salt(("modern_menu", item.id))
                                        .width(150.0)
                                        .selected_text(shown)
                                        .show_ui(ui, |ui| {
                                            for (ci, c) in choices.iter().enumerate() {
                                                if ui.selectable_label(ci == idx, *c).clicked() {
                                                    next = Some(MenuValue::Index(ci));
                                                }
                                            }
                                        });
                                }
                                ItemKind::Int { min, max, step } => {
                                    let mut v = match cur {
                                        MenuValue::Int(i) => i,
                                        _ => min,
                                    };
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut v)
                                                .range(min..=max)
                                                .speed(step.max(1) as f64),
                                        )
                                        .changed()
                                    {
                                        next = Some(MenuValue::Int(v));
                                    }
                                }
                                ItemKind::Float { min, max, step } => {
                                    let mut v = match cur {
                                        MenuValue::Float(f) => f,
                                        _ => min,
                                    };
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut v)
                                                .range(min..=max)
                                                .speed(f64::from(step.max(0.1)))
                                                .fixed_decimals(1),
                                        )
                                        .changed()
                                    {
                                        next = Some(MenuValue::Float(v));
                                    }
                                }
                                ItemKind::Action => {
                                    if ui.small_button("Run").clicked() {
                                        next = Some(MenuValue::None);
                                    }
                                }
                            }
                        });
                    });
                    if let Some(val) = next {
                        modern.menu_values.insert(item.id, val);
                        audio.send_command(AudioCommand::Program(ProgramEdit::Settings(
                            SettingsEdit {
                                id: item.id,
                                value: val,
                            },
                        )));
                    }
                }
                ui.add_space(4.0);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_drawer_renders_all_tabs_cleanly() {
        let ctx = egui::Context::default();
        let (audio, _rx) = AudioHandle::new();
        let mut modern = ModernUiState::new(true);
        modern.settings_open = true;
        let mut library = BackupLibraryState::new();
        let mut os_update = OsUpdatePanel::new(None, None);
        for tab in SettingsTab::ALL {
            modern.settings_tab = tab;
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                render_settings_drawer(ctx, &mut modern, &audio, &mut library, &mut os_update);
            });
        }
    }
}
