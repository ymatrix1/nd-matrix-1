//! Effects & Master rack bay (Emerald): Mod 1/2, Amp/EQ, Delay, Comp GR meter, Reverb room grid.

use super::{module_card_frame, sub_panel};
use crate::audio::{AudioCommand, AudioHandle, FxEdit, FxFlag, FxFloat};
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::theme::ACCENT_FX;
use crate::modern_ui::widgets::{arc_knob, chip_button, gain_reduction_meter, power_button};
use crate::panel::Stage4PanelState;
use egui::{Ui, Vec2};
use nord_core::fx::{Mod1Type, Mod2Type, ReverbColor, ReverbModel};

pub fn render_effects_bay(
    ui: &mut Ui,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
) {
    let morph = modern.morph_assign_source.is_some();
    module_card_frame(ACCENT_FX).show(ui, |ui| {
        ui.horizontal(|ui| {
            let mut fx_on = true;
            let _ = power_button(ui, &mut fx_on, ACCENT_FX);
            ui.label(
                egui::RichText::new("EFFECTS")
                    .size(10.5)
                    .strong()
                    .color(ACCENT_FX),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for (idx, lbl) in [(3, "Glb"), (2, "Syn"), (1, "Pno"), (0, "Org")] {
                    if chip_button(ui, lbl, state.fx_focus == idx, ACCENT_FX).clicked() {
                        state.fx_focus = idx;
                    }
                }
            });
        });
        ui.separator();

        egui::Grid::new("modern_fx_2x3")
            .num_columns(2)
            .spacing(Vec2::new(6.0, 6.0))
            .show(ui, |ui| {
                // Row 1: Mod 1 & Mod 2
                sub_panel(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("MOD 1")
                                .size(9.0)
                                .strong()
                                .color(ACCENT_FX),
                        );
                        egui::ComboBox::from_id_salt("modern_mod1")
                            .width(78.0)
                            .selected_text(format!("{:?}", state.mod1_type))
                            .show_ui(ui, |ui| {
                                for m in [
                                    Mod1Type::Tremolo,
                                    Mod1Type::AutoPan,
                                    Mod1Type::RingMod,
                                    Mod1Type::Wah,
                                    Mod1Type::AutoWah,
                                    Mod1Type::Pump,
                                ] {
                                    if ui
                                        .selectable_value(&mut state.mod1_type, m, format!("{m:?}"))
                                        .changed()
                                    {
                                        audio.send_command(AudioCommand::SetFxMod1 {
                                            kind: state.mod1_type,
                                            rate: state.mod1_rate,
                                            amount: state.mod1_amount,
                                        });
                                    }
                                }
                            });
                    });
                    ui.horizontal(|ui| {
                        let r = arc_knob(
                            ui,
                            "Rate",
                            &mut state.mod1_rate,
                            0.0,
                            1.0,
                            0.4,
                            "%",
                            ACCENT_FX,
                            24.0,
                            morph,
                        );
                        let a = arc_knob(
                            ui,
                            "Amt",
                            &mut state.mod1_amount,
                            0.0,
                            1.0,
                            0.0,
                            "%",
                            ACCENT_FX,
                            24.0,
                            morph,
                        );
                        if r || a {
                            audio.send_command(AudioCommand::SetFxMod1 {
                                kind: state.mod1_type,
                                rate: state.mod1_rate,
                                amount: state.mod1_amount,
                            });
                            modern.dirty = true;
                        }
                    });
                });

                sub_panel(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("MOD 2")
                                .size(9.0)
                                .strong()
                                .color(ACCENT_FX),
                        );
                        egui::ComboBox::from_id_salt("modern_mod2")
                            .width(78.0)
                            .selected_text(format!("{:?}", state.mod2_type))
                            .show_ui(ui, |ui| {
                                for m in [
                                    Mod2Type::Chorus,
                                    Mod2Type::Flanger,
                                    Mod2Type::Phaser,
                                    Mod2Type::Vibe,
                                    Mod2Type::Ensemble,
                                    Mod2Type::Spin,
                                ] {
                                    if ui
                                        .selectable_value(&mut state.mod2_type, m, format!("{m:?}"))
                                        .changed()
                                    {
                                        audio.send_command(AudioCommand::SetFxMod2 {
                                            kind: state.mod2_type,
                                            rate: state.mod2_rate,
                                            amount: state.mod2_amount,
                                        });
                                    }
                                }
                            });
                    });
                    ui.horizontal(|ui| {
                        let r = arc_knob(
                            ui,
                            "Rate",
                            &mut state.mod2_rate,
                            0.0,
                            1.0,
                            0.3,
                            "%",
                            ACCENT_FX,
                            24.0,
                            false,
                        );
                        let a = arc_knob(
                            ui,
                            "Amt",
                            &mut state.mod2_amount,
                            0.0,
                            1.0,
                            0.35,
                            "%",
                            ACCENT_FX,
                            24.0,
                            morph,
                        );
                        if r || a {
                            audio.send_command(AudioCommand::SetFxMod2 {
                                kind: state.mod2_type,
                                rate: state.mod2_rate,
                                amount: state.mod2_amount,
                            });
                            modern.dirty = true;
                        }
                    });
                });
                ui.end_row();

                // Row 2: Delay & Amp/EQ
                let fx_slot = (state.fx_focus as u8).min(5);
                sub_panel(ui, |ui| {
                    ui.horizontal(|ui| {
                        if chip_button(ui, "DELAY", state.delay_on, ACCENT_FX).clicked() {
                            state.delay_on = !state.delay_on;
                            audio.send_command(AudioCommand::SetFxDelay {
                                enabled: state.delay_on,
                                feedback: state.delay_feedback,
                                mix: state.delay_mix,
                            });
                        }
                        if chip_button(ui, "PP", modern.fx_dly_pp, ACCENT_FX).clicked() {
                            modern.fx_dly_pp = !modern.fx_dly_pp;
                            audio.send_command(AudioCommand::Fx(FxEdit::Flag {
                                slot: fx_slot,
                                param: FxFlag::DelayPingPong,
                                on: modern.fx_dly_pp,
                            }));
                        }
                        if chip_button(ui, "Ana", modern.fx_dly_ana, ACCENT_FX).clicked() {
                            modern.fx_dly_ana = !modern.fx_dly_ana;
                            audio.send_command(AudioCommand::Fx(FxEdit::Flag {
                                slot: fx_slot,
                                param: FxFlag::DelayAnalog,
                                on: modern.fx_dly_ana,
                            }));
                        }
                    });
                    ui.horizontal(|ui| {
                        let f = arc_knob(
                            ui,
                            "Fdbk",
                            &mut state.delay_feedback,
                            0.0,
                            1.0,
                            0.35,
                            "%",
                            ACCENT_FX,
                            24.0,
                            false,
                        );
                        let m = arc_knob(
                            ui,
                            "Mix",
                            &mut state.delay_mix,
                            0.0,
                            1.0,
                            0.25,
                            "%",
                            ACCENT_FX,
                            24.0,
                            morph,
                        );
                        if f || m {
                            audio.send_command(AudioCommand::SetFxDelay {
                                enabled: state.delay_on,
                                feedback: state.delay_feedback,
                                mix: state.delay_mix,
                            });
                            modern.dirty = true;
                        }
                    });
                });

                sub_panel(ui, |ui| {
                    ui.label(
                        egui::RichText::new("AMP / EQ")
                            .size(9.0)
                            .strong()
                            .color(ACCENT_FX),
                    );
                    ui.horizontal(|ui| {
                        let l = arc_knob(
                            ui,
                            "Low",
                            &mut state.eq_bass,
                            -12.0,
                            12.0,
                            0.0,
                            "dB",
                            ACCENT_FX,
                            22.0,
                            false,
                        );
                        let m = arc_knob(
                            ui,
                            "Mid",
                            &mut state.eq_mid,
                            -12.0,
                            12.0,
                            0.0,
                            "dB",
                            ACCENT_FX,
                            22.0,
                            false,
                        );
                        let h = arc_knob(
                            ui,
                            "High",
                            &mut state.eq_treble,
                            -12.0,
                            12.0,
                            0.0,
                            "dB",
                            ACCENT_FX,
                            22.0,
                            false,
                        );
                        let d = arc_knob(
                            ui,
                            "Drv",
                            &mut state.eq_drive,
                            0.0,
                            1.0,
                            0.0,
                            "%",
                            ACCENT_FX,
                            22.0,
                            morph,
                        );
                        if l || m || h || d {
                            audio.send_command(AudioCommand::SetFxEq {
                                drive: state.eq_drive,
                                bass: state.eq_bass,
                                mid: state.eq_mid,
                                mid_freq: state.eq_mid_freq,
                                treble: state.eq_treble,
                            });
                            modern.dirty = true;
                        }
                    });
                });
                ui.end_row();

                // Row 3: Comp (with GR Meter) & Reverb (with 3x2 Room Grid)
                sub_panel(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("COMP")
                                .size(9.0)
                                .strong()
                                .color(ACCENT_FX),
                        );
                        if chip_button(ui, "Fast", modern.fx_comp_fast, ACCENT_FX).clicked() {
                            modern.fx_comp_fast = !modern.fx_comp_fast;
                            audio.send_command(AudioCommand::Fx(FxEdit::Flag {
                                slot: fx_slot,
                                param: FxFlag::CompFast,
                                on: modern.fx_comp_fast,
                            }));
                        }
                    });
                    ui.horizontal(|ui| {
                        if arc_knob(
                            ui,
                            "Amt",
                            &mut state.master_comp,
                            0.0,
                            1.0,
                            0.25,
                            "%",
                            ACCENT_FX,
                            26.0,
                            false,
                        ) {
                            audio.send_command(AudioCommand::SetMasterComp(state.master_comp));
                            audio.send_command(AudioCommand::Fx(FxEdit::Float {
                                slot: fx_slot,
                                param: FxFloat::CompAmount,
                                value: state.master_comp,
                            }));
                            modern.dirty = true;
                        }
                        gain_reduction_meter(ui, state.master_comp);
                    });
                });

                sub_panel(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("REVERB")
                                .size(9.0)
                                .strong()
                                .color(ACCENT_FX),
                        );
                        if chip_button(ui, "Chor", modern.fx_rev_var, ACCENT_FX).clicked() {
                            modern.fx_rev_var = !modern.fx_rev_var;
                            audio.send_command(AudioCommand::Fx(FxEdit::Flag {
                                slot: fx_slot,
                                param: FxFlag::ReverbVariation,
                                on: modern.fx_rev_var,
                            }));
                        }
                        if chip_button(ui, "Bright", modern.fx_rev_bright, ACCENT_FX).clicked() {
                            modern.fx_rev_bright = !modern.fx_rev_bright;
                            let color = if modern.fx_rev_bright {
                                ReverbColor::Bright
                            } else {
                                ReverbColor::Normal
                            };
                            audio.send_command(AudioCommand::Fx(FxEdit::ReverbColor {
                                slot: fx_slot,
                                color,
                            }));
                        }
                    });
                    ui.horizontal(|ui| {
                        if arc_knob(
                            ui,
                            "Mix",
                            &mut state.reverb_mix,
                            0.0,
                            1.0,
                            0.35,
                            "%",
                            ACCENT_FX,
                            26.0,
                            morph,
                        ) {
                            audio.send_command(AudioCommand::SetFxReverb {
                                model: state.reverb_model,
                                mix: state.reverb_mix,
                            });
                            modern.dirty = true;
                        }
                        egui::Grid::new("modern_rev_rooms")
                            .num_columns(3)
                            .spacing(Vec2::new(3.0, 3.0))
                            .show(ui, |ui| {
                                for (i, (lbl, m)) in [
                                    ("Spring", ReverbModel::Spring),
                                    ("Booth", ReverbModel::Booth),
                                    ("Room", ReverbModel::Room),
                                    ("Stage", ReverbModel::Stage),
                                    ("Hall", ReverbModel::Hall),
                                    ("Cath", ReverbModel::Cathedral),
                                ]
                                .into_iter()
                                .enumerate()
                                {
                                    if chip_button(ui, lbl, state.reverb_model == m, ACCENT_FX)
                                        .clicked()
                                    {
                                        state.reverb_model = m;
                                        audio.send_command(AudioCommand::SetFxReverb {
                                            model: state.reverb_model,
                                            mix: state.reverb_mix,
                                        });
                                        modern.dirty = true;
                                    }
                                    if i % 3 == 2 {
                                        ui.end_row();
                                    }
                                }
                            });
                    });
                });
                ui.end_row();
            });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effects_bay_renders_cleanly() {
        let ctx = egui::Context::default();
        let (audio, _rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                render_effects_bay(ui, &mut state, &mut modern, &audio);
            });
        });
    }
}
