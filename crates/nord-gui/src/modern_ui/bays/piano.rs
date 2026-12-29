//! Piano engine bay (Sky): category, timbre, KBD touch, string/pedal resonance, soft release.

use super::layer_fader::layer_fader;
use super::{bay_card, header, layer_controls, piano_missing, sub_panel, zone_and_flags_strip};
use crate::audio::{AudioCommand, AudioHandle, PianoEdit};
use crate::library::BackupLibraryState;
use crate::modern_ui::fx_focus::piano_fx_press;
use crate::modern_ui::ladders::Lane;
use crate::modern_ui::layer_views::PianoView;
use crate::modern_ui::state::{BrowserScope, ModernUiState, SettingsTab};
use crate::modern_ui::theme;
use crate::modern_ui::theme::tokens;
use crate::modern_ui::theme::{accent_fx, accent_piano, text_muted};
use crate::modern_ui::widgets::{
    chip_button, gradient_primary_button, music_note_badge, power_button,
};
use crate::modern_ui::zones::Section;
use crate::panel::Stage4PanelState;
use egui::{Stroke, Ui};
use nord_core::cbin::piano_preset::timbre_of_raw;
use nord_core::piano::timbre_filter::{CLAV_BRILLIANT, CLAV_SOFT, CLAV_TREBLE};
use nord_core::piano::{PianoCategory, PianoTimbre, VelocityTouch};

pub fn render_piano_bay(
    ui: &mut Ui,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    library: &BackupLibraryState,
) {
    let bank_loaded = library.archive.is_some()
        || state.loaded_piano_name.is_some()
        || state.loaded_piano_b_name.is_some();
    let pi = modern.kb.focus(Section::Piano);
    let mut pv = if pi == 0 {
        PianoView::from_state(state, modern)
    } else {
        modern.piano_view_b
    };
    bay_card(ui, accent_piano(), |ui| {
        let mut section_on = state.piano_a_active || state.piano_b_active;
        ui.horizontal(|ui| {
            if power_button(ui, &mut section_on, accent_piano()).clicked() {
                state.piano_a_active = section_on;
                if !section_on {
                    state.piano_b_active = false;
                }
                audio.send_command(AudioCommand::SetLayerActive(2, state.piano_a_active));
                audio.send_command(AudioCommand::SetLayerActive(3, state.piano_b_active));
            }
            ui.label(
                egui::RichText::new("PIANO")
                    .size(10.5)
                    .strong()
                    .color(accent_piano()),
            );
            let pname = state
                .piano_display_name(pi)
                .unwrap_or_else(|| "No Piano Sample Loaded".to_owned());
            if header::sound_header(ui, "piano", &pname, accent_piano(), |ui| {
                if chip_button(ui, "FX", state.fx_focus == 1, accent_fx()).clicked() {
                    crate::modern_ui::fx_modes::leave_modes_and_send(state, audio);
                    let b_active = state.piano_b_active;
                    piano_fx_press(&mut state.fx_focus, &mut state.fx_ui.piano_b, b_active);
                }
                if super::init_chip(ui, state, audio, Section::Piano, pi, accent_piano()) {
                    pv = PianoView::default();
                    // Layer Init also restores the level.
                    if pi == 0 {
                        state.piano_a_level = 0.8;
                    } else {
                        state.piano_b_level = 0.8;
                    }
                }
                let piano_solo = (state.piano_a_active || state.piano_b_active)
                    && !state.organ_a_active
                    && !state.organ_b_active
                    && !state.synth_a_active
                    && !state.synth_b_active
                    && !state.synth_c_active;
                if chip_button(ui, "S", piano_solo, accent_piano())
                    .on_hover_text("Solo Piano section")
                    .clicked()
                {
                    super::apply_solo(state, audio, Section::Piano);
                }
            }) {
                modern.browser_open = true;
                modern.browser_scope = BrowserScope::Piano;
            }
        });
        ui.separator();

        if !(state.piano_a_active || state.piano_b_active) && bank_loaded {
            ui.multiply_opacity(0.42);
        }

        if !bank_loaded {
            // Clear inline empty state matching the HTML mockup's centered card + gradient CTA
            ui.vertical_centered(|ui| {
                ui.add_space(48.0);
                music_note_badge(ui, accent_piano());
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Piano Library Not Loaded")
                        .size(14.5)
                        .strong()
                        .color(theme::text_primary()),
                );
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(
                        "Load a sound library to unlock Grand, Upright\n& Electric Pianos. Organ & Synth work right away.",
                    )
                    .size(11.0)
                    .color(theme::text_secondary()),
                );
                ui.add_space(14.0);
                ui.allocate_ui_with_layout(
                    egui::Vec2::new(236.0, 30.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if gradient_primary_button(ui, "Load Library...", 136.0, tokens::BUTTON_HEIGHT).clicked() {
                            modern.settings_open = true;
                            modern.settings_tab = SettingsTab::Library;
                        }
                        if ui
                            .add_sized(
                                [92.0, tokens::BUTTON_HEIGHT],
                                egui::Button::new(
                                    egui::RichText::new("Quick Setup")
                                        .size(11.0)
                                        .color(theme::text_primary()),
                                )
                                .fill(theme::bg_surface_2())
                                .stroke(Stroke::new(1.0_f32, theme::border_strong()))
                                .corner_radius(crate::modern_ui::theme::corner(6)),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            modern.setup_wizard_open = true;
                        }
                    },
                );
            });
            return;
        }

        ui.horizontal_top(|ui| {
            // Layer Strip
            ui.vertical(|ui| {
                ui.set_width(68.0);
                ui.horizontal(|ui| {
                    ui.add_space(7.0);
                    ui.spacing_mut().item_spacing.x = 12.0;
                    ui.vertical(|ui| {
                        if layer_controls(
                            ui,
                            "A",
                            &mut state.piano_a_active,
                            &mut modern.kb,
                            Section::Piano,
                            0,
                            accent_piano(),
                        ) {
                            audio.send_command(AudioCommand::SetLayerActive(
                                2,
                                state.piano_a_active,
                            ));
                        }
                        let lane = (accent_piano(), Lane::WIDE);
                        let level = &mut state.piano_a_level;
                        if layer_fader(ui, audio, 2, state.piano_a_active, level, lane) {
                            audio.send_command(AudioCommand::SetPianoLevel(state.piano_a_level));
                            modern.dirty = true;
                        }
                    });
                    ui.vertical(|ui| {
                        if layer_controls(
                            ui,
                            "B",
                            &mut state.piano_b_active,
                            &mut modern.kb,
                            Section::Piano,
                            1,
                            accent_piano(),
                        ) {
                            audio.send_command(AudioCommand::SetLayerActive(
                                3,
                                state.piano_b_active,
                            ));
                        }
                        let lane = (accent_piano(), Lane::WIDE);
                        let level = &mut state.piano_b_level;
                        if layer_fader(ui, audio, 3, state.piano_b_active, level, lane) {
                            audio.send_command(AudioCommand::SetPianoBLevel(state.piano_b_level));
                            modern.dirty = true;
                        }
                    });
                });
                let focus = modern.kb.focus(Section::Piano) as u8;
                let mut zones = modern.kb.zones(Section::Piano);
                let mut aux = modern.kb.aux(Section::Piano);
                let before = (zones, modern.piano_sus, modern.piano_pb, aux);
                let (oct_chg, flags_chg) = zone_and_flags_strip(
                    ui,
                    accent_piano(),
                    &mut pv.octave,
                    &mut modern.piano_sus,
                    &mut modern.piano_pb,
                    &mut aux,
                    &mut zones,
                    state.split_active,
                );
                if oct_chg {
                    audio.send_command(AudioCommand::Piano(PianoEdit::OctaveShift {
                        layer: pi as u8,
                        octaves: pv.octave,
                    }));
                    modern.dirty = true;
                }
                if flags_chg {
                    modern.kb.set_zones(Section::Piano, zones);
                    modern.kb.set_aux(Section::Piano, aux);
                    // Only what was clicked: the other values belong to the program.
                    if zones != before.0 {
                        audio.send_command(AudioCommand::Piano(PianoEdit::Zone {
                            layer: focus,
                            leds: zones,
                        }));
                    }
                    if modern.piano_sus != before.1 {
                        audio.send_command(AudioCommand::Piano(PianoEdit::Sustped(
                            modern.piano_sus,
                        )));
                    }
                    if modern.piano_pb != before.2 {
                        audio.send_command(AudioCommand::Piano(PianoEdit::Pstick(modern.piano_pb)));
                    }
                    if aux != before.3 {
                        audio.send_command(AudioCommand::Piano(PianoEdit::AuxKb {
                            layer: focus,
                            on: aux,
                        }));
                    }
                    modern.dirty = true;
                }
            });

            // Piano Controls
            ui.vertical(|ui| {
                sub_panel(ui, |ui| {
                    ui.label(
                        egui::RichText::new("CATEGORY")
                            .size(8.5)
                            .strong()
                            .color(text_muted()),
                    );
                    ui.horizontal_wrapped(|ui| {
                        for (lbl, cat) in [
                            ("Grand", PianoCategory::Grand),
                            ("Upright", PianoCategory::Upright),
                            ("Electric", PianoCategory::Electric),
                            ("Clav/Hps", PianoCategory::Clav),
                            ("Digital", PianoCategory::Digital),
                            ("Misc", PianoCategory::Misc),
                        ] {
                            let on = [state.piano_a_active, state.piano_b_active][pi];
                            let missing = library.piano_missing[pi].filter(|_| on);
                            let lit = piano_missing::type_led(ui, missing, cat, pv.category);
                            if chip_button(ui, lbl, lit, accent_piano()).clicked() {
                                pv.category = cat;
                                audio.send_command(AudioCommand::Piano(PianoEdit::LayerCategory {
                                    layer: pi as u8,
                                    category: cat,
                                }));
                                modern.dirty = true;
                            }
                        }
                    });
                });

                sub_panel(ui, |ui| {
                    ui.label(
                        egui::RichText::new("ACOUSTICS")
                            .size(8.5)
                            .strong()
                            .color(text_muted()),
                    );
                    ui.horizontal_wrapped(|ui| {
                        let mut chg = false;
                        if chip_button(ui, "String Res", pv.string_res, accent_piano()).clicked() {
                            pv.string_res = !pv.string_res;
                            chg = true;
                        }
                        if chip_button(ui, "Soft Rel", pv.soft_release, accent_piano()).clicked() {
                            pv.soft_release = !pv.soft_release;
                            audio.send_command(AudioCommand::Piano(PianoEdit::SoftRelease {
                                layer: pi as u8,
                                on: pv.soft_release,
                            }));
                            modern.dirty = true;
                        }
                        if chip_button(ui, "Pedal Noise", pv.pedal_noise, accent_piano()).clicked()
                        {
                            pv.pedal_noise = !pv.pedal_noise;
                            chg = true;
                        }
                        if chg {
                            audio.send_command(AudioCommand::Piano(PianoEdit::LayerAcoustics {
                                layer: pi as u8,
                                string_res: pv.string_res,
                                pedal_noise: pv.pedal_noise,
                            }));
                            modern.dirty = true;
                        }
                    });
                });

                sub_panel(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new("KB TOUCH")
                                .size(8.5)
                                .strong()
                                .color(text_muted()),
                        );
                        for (lbl, t) in [
                            ("Light", VelocityTouch::Light),
                            ("Normal", VelocityTouch::Medium),
                            ("Heavy", VelocityTouch::Heavy),
                        ] {
                            if chip_button(ui, lbl, pv.touch == t, accent_piano()).clicked() {
                                pv.touch = t;
                                audio.send_command(AudioCommand::Piano(PianoEdit::LayerTouch {
                                    layer: pi as u8,
                                    touch: t,
                                }));
                                modern.dirty = true;
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new("DYN COMP")
                                .size(8.5)
                                .strong()
                                .color(text_muted()),
                        );
                        for lvl in 0..=3u8 {
                            let lbl = ["Off", "1", "2", "3"][lvl as usize];
                            if chip_button(ui, lbl, pv.dyn_comp == lvl, accent_piano()).clicked() {
                                pv.dyn_comp = lvl;
                                audio.send_command(AudioCommand::Piano(PianoEdit::DynComp {
                                    layer: pi as u8,
                                    amount: lvl,
                                }));
                                modern.dirty = true;
                            }
                        }
                        ui.label(
                            egui::RichText::new("UNI")
                                .size(8.5)
                                .strong()
                                .color(text_muted()),
                        );
                        for lvl in 0..=3u8 {
                            let lbl = ["Off", "1", "2", "3"][lvl as usize];
                            if chip_button(ui, lbl, pv.unison == lvl, accent_piano()).clicked() {
                                pv.unison = lvl;
                                audio.send_command(AudioCommand::Piano(PianoEdit::Unison {
                                    layer: pi as u8,
                                    amount: lvl,
                                }));
                                modern.dirty = true;
                            }
                        }
                    });
                });

                sub_panel(ui, |ui| {
                    ui.label(
                        egui::RichText::new("TIMBRE VOICING")
                            .size(8.5)
                            .strong()
                            .color(text_muted()),
                    );
                    ui.horizontal_wrapped(|ui| {
                        for (lbl, tim) in [
                            ("Neutral", PianoTimbre::Off),
                            ("Soft", PianoTimbre::Soft),
                            ("Mid", PianoTimbre::Mid),
                            ("Bright", PianoTimbre::Bright),
                            ("Dyno 1", PianoTimbre::Dyno1),
                            ("Dyno 2", PianoTimbre::Dyno2),
                        ] {
                            // Dyno 1 and 2 are electric piano settings (manual p.26). A stored
                            // one on another type stays lit and can be picked again.
                            let dyno = matches!(tim, PianoTimbre::Dyno1 | PianoTimbre::Dyno2);
                            let offered =
                                !dyno || pv.category == PianoCategory::Electric || pv.timbre == tim;
                            let chip = ui.add_enabled_ui(offered, |ui| {
                                chip_button(ui, lbl, pv.timbre == tim, accent_piano())
                            });
                            if chip.inner.clicked() {
                                pv.timbre = tim;
                                audio.send_command(AudioCommand::Piano(PianoEdit::LayerTimbre {
                                    layer: pi as u8,
                                    timbre: tim,
                                }));
                                modern.dirty = true;
                            }
                        }
                    });
                    // Clavinet pick-up EQ: three rocker switches (manual p.26).
                    // Dimmed in the plugin, which has no host parameter for it (D1573).
                    if pv.category == PianoCategory::Clav {
                        ui.add_enabled_ui(audio.control().is_some(), |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    egui::RichText::new("CLAV EQ")
                                        .size(8.5)
                                        .strong()
                                        .color(text_muted()),
                                );
                                for (lbl, bit) in [
                                    ("Soft", CLAV_SOFT),
                                    ("Treble", CLAV_TREBLE),
                                    ("Brilliant", CLAV_BRILLIANT),
                                ] {
                                    let bits = pv.rocker_bits();
                                    if chip_button(ui, lbl, bits & bit != 0, accent_piano())
                                        .on_hover_text("Clavinet pick-up EQ rocker")
                                        .clicked()
                                    {
                                        pv.rocker = bits ^ bit;
                                        pv.timbre = timbre_of_raw(pv.rocker);
                                        audio.send_command(AudioCommand::Piano(
                                            PianoEdit::LayerRocker {
                                                layer: pi as u8,
                                                rocker: pv.rocker,
                                            },
                                        ));
                                        modern.dirty = true;
                                    }
                                }
                            });
                        });
                    }
                });
            });
        });
    });
    if pi == 0 {
        pv.store(state, modern);
    } else {
        modern.piano_view_b = pv;
    }
    super::layer_clipboard::run_pending(ui.ctx(), state, modern, audio);
}

#[cfg(test)]
#[path = "piano_tests.rs"]
mod manual_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn piano_bay_renders_cleanly() {
        let ctx = egui::Context::default();
        let (audio, _rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let library = BackupLibraryState::new();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                render_piano_bay(ui, &mut state, &mut modern, &audio, &library);
            });
        });
    }
}
