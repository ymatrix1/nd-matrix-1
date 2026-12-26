//! Effects & Master rack bay (Emerald): Mod 1/2, Amp/EQ, Delay, Comp, Reverb room grid.
//!
//! Every control shows and edits the chain of the selected tab (`fx_ui.chains[slot]`) and sends
//! only the `FxEdit`s it changes (`commit`).

use super::{bay_card, spaced_knob_row};
use crate::audio::{AudioHandle, FxEdit};
use crate::modern_ui::fx_focus::modern_fx_slot;
use crate::modern_ui::fx_modes;
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::theme::ACCENT_FX;
use crate::modern_ui::widgets::{arc_knob, chip_button, led_dot, modern_select, power_button};
use crate::panel::ui_state::fx::{ChainUi, Tone, Unit, MOD1, MOD2, REVERB};
use crate::panel::Stage4PanelState;
use egui::{Ui, Vec2};
use nord_core::fx::{Mod1Type, Mod2Type, ReverbModel};

/// A tab press: GROUP / GLOBAL mode changes of the tab go to the engine (and the host).
fn send_tab(state: &mut Stage4PanelState, audio: &AudioHandle, tab: usize) {
    let edits = fx_modes::select_tab(state, tab);
    fx_modes::send_edits(state, audio, edits);
}

/// Stores `new` as the chain of `slot` and sends the edits that differ. A unit switched on or
/// off sends all of its settings. `true` if anything changed.
fn commit(state: &mut Stage4PanelState, audio: &AudioHandle, slot: u8, new: ChainUi) -> bool {
    let old = state.fx_ui.chains[usize::from(slot)].clone();
    if new == old {
        return false;
    }
    state.fx_ui.chains[usize::from(slot)] = new.clone();
    let mut out: Vec<FxEdit> = Vec::new();
    for unit in [
        Unit::Mod1,
        Unit::Mod2,
        Unit::Amp,
        Unit::Comp,
        Unit::Delay,
        Unit::Reverb,
    ] {
        let before = old.edits(unit, slot);
        if before == new.edits(unit, slot) {
            continue;
        }
        let on = |c: &ChainUi| match unit {
            Unit::Mod1 => c.mod1_on,
            Unit::Mod2 => c.mod2_on,
            Unit::Amp => c.amp_on,
            Unit::Comp => c.comp_on,
            Unit::Delay => c.delay_on,
            Unit::Reverb => c.reverb_on,
        };
        let switched = on(&old) != on(&new);
        let edits = state.fx_ui.after_edit(usize::from(slot), unit);
        out.extend(
            edits
                .into_iter()
                .filter(|e| switched || !before.contains(e)),
        );
    }
    fx_modes::send_edits(state, audio, out);
    true
}

pub fn render_effects_bay(
    ui: &mut Ui,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
) {
    fx_modes::flush(state, audio);
    let morph = modern.morph_assign_source.is_some();
    bay_card(ui, ACCENT_FX, |ui| {
        ui.horizontal(|ui| {
            let mut rack_on = fx_modes::racks_on(state);
            if power_button(ui, &mut rack_on, ACCENT_FX)
                .on_hover_text("Layer Effects ON: off bypasses all effects of every layer (effect state is kept)")
                .clicked()
            {
                let edits = fx_modes::set_racks(state, rack_on);
                fx_modes::send_edits(state, audio, edits);
                modern.dirty = true;
            }
            ui.label(egui::RichText::new("EFFECTS").size(10.5).strong().color(
                if fx_modes::racks_on(state) {
                    ACCENT_FX
                } else {
                    crate::modern_ui::theme::TEXT_MUTED
                },
            ));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if chip_button(
                    ui,
                    "Grp S",
                    state.fx_focus == fx_modes::TAB_GRP_S,
                    ACCENT_FX,
                )
                .clicked()
                {
                    send_tab(state, audio, fx_modes::TAB_GRP_S);
                }
                if chip_button(
                    ui,
                    "Grp P",
                    state.fx_focus == fx_modes::TAB_GRP_P,
                    ACCENT_FX,
                )
                .clicked()
                {
                    send_tab(state, audio, fx_modes::TAB_GRP_P);
                }
                ui.add_space(4.0);
                // Exact 132x21 segmented [ Pno | Org | Syn | Glb ] capsule (pixel-matched to Grp P / Grp S height)
                let (cap_rect, _) =
                    ui.allocate_exact_size(Vec2::new(132.0, 21.0), egui::Sense::hover());
                ui.painter().rect(
                    cap_rect,
                    egui::CornerRadius::same(5),
                    crate::modern_ui::theme::bg_inset(),
                    egui::Stroke::new(1.0_f32, crate::modern_ui::theme::border_subtle()),
                    egui::StrokeKind::Inside,
                );
                let inner = cap_rect.shrink(2.0);
                let seg_w = inner.width() / 4.0;
                for (i, (idx, lbl)) in [(1, "Pno"), (0, "Org"), (2, "Syn"), (3, "Glb")]
                    .into_iter()
                    .enumerate()
                {
                    let seg = egui::Rect::from_min_max(
                        egui::Pos2::new(inner.left() + i as f32 * seg_w, inner.top()),
                        egui::Pos2::new(inner.left() + (i + 1) as f32 * seg_w, inner.bottom()),
                    );
                    let id = ui.make_persistent_id(("fx_focus_seg", idx));
                    let resp = ui
                        .interact(seg, id, egui::Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    let active = state.fx_focus == idx;
                    if active {
                        ui.painter().rect_filled(
                            seg,
                            egui::CornerRadius::same(4),
                            crate::modern_ui::theme::bg_surface_3(),
                        );
                    } else if resp.hovered() {
                        ui.painter().rect_filled(
                            seg,
                            egui::CornerRadius::same(4),
                            crate::modern_ui::theme::bg_surface_2(),
                        );
                    }
                    let txt = if active {
                        crate::modern_ui::theme::text_primary()
                    } else {
                        crate::modern_ui::theme::TEXT_MUTED
                    };
                    ui.painter().text(
                        seg.center(),
                        egui::Align2::CENTER_CENTER,
                        lbl,
                        egui::FontId::proportional(9.5),
                        txt,
                    );
                    if resp.clicked() {
                        send_tab(state, audio, idx);
                    }
                }
            });
        });
        ui.separator();

        // Greyed and not editable while bypassed: an edit then would be lost when the saved
        // Delay / Reverb values come back on switch-on.
        let racks_on = fx_modes::racks_on(state);
        let fx_slot = modern_fx_slot(state.fx_focus, state.fx_ui.piano_b);
        let mut c = state.fx_ui.chains[usize::from(fx_slot)].clone();
        ui.add_enabled_ui(racks_on, |ui| {
            let gap = 8.0_f32;
            let card_w = ((ui.available_width() - gap) * 0.5).max(228.0);
            let inner_w = (card_w - 16.0).max(212.0);
            let fx_card = |ui: &mut Ui, min_h: f32, body: Box<dyn FnOnce(&mut Ui) + '_>| {
                let fill = if crate::modern_ui::theme::is_light_mode() {
                    egui::Color32::from_rgb(241, 245, 249)
                } else {
                    egui::Color32::from_rgba_unmultiplied(11, 14, 20, 185)
                };
                egui::Frame::NONE
                    .fill(fill)
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        crate::modern_ui::theme::border_subtle(),
                    ))
                    .corner_radius(egui::CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(inner_w);
                            ui.set_min_height(min_h);
                            body(ui);
                        });
                    });
            };

            // Row 1: Mod 1 & Mod 2
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                fx_card(
                    ui,
                    78.0,
                    Box::new(|ui| {
                        ui.horizontal(|ui| {
                            led_dot(ui, c.mod1_on, ACCENT_FX);
                            ui.label(
                                egui::RichText::new("MOD 1")
                                    .size(9.5)
                                    .strong()
                                    .color(ACCENT_FX),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    const OPTS: [(&str, Mod1Type); 7] = [
                                        ("Off", Mod1Type::Off),
                                        ("Tremolo", Mod1Type::Tremolo),
                                        ("AutoPan", Mod1Type::AutoPan),
                                        ("RingMod", Mod1Type::RingMod),
                                        ("Wah", Mod1Type::Wah),
                                        ("AutoWah", Mod1Type::AutoWah),
                                        ("Pump", Mod1Type::Pump),
                                    ];
                                    let mut kind = match MOD1[c.mod1_sel.min(5)].engine {
                                        Some(k) if c.mod1_on => k,
                                        _ => Mod1Type::Off,
                                    };
                                    if modern_select(
                                        ui,
                                        "modern_mod1",
                                        &mut kind,
                                        &OPTS,
                                        96.0,
                                        ACCENT_FX,
                                    ) {
                                        c.mod1_on = kind != Mod1Type::Off;
                                        if let Some(i) =
                                            MOD1.iter().position(|m| m.engine == Some(kind))
                                        {
                                            c.mod1_sel = i;
                                        }
                                    }
                                },
                            );
                        });
                        ui.add_space(4.0);
                        spaced_knob_row(ui, 2, 50.0, |ui| {
                            arc_knob(
                                ui,
                                "Rate",
                                &mut c.mod1_rate,
                                0.1,
                                10.0,
                                2.0,
                                "Hz",
                                ACCENT_FX,
                                24.0,
                                morph,
                            );
                            arc_knob(
                                ui,
                                "Amt",
                                &mut c.mod1_amount,
                                0.0,
                                1.0,
                                0.0,
                                "ten",
                                ACCENT_FX,
                                24.0,
                                morph,
                            );
                        });
                    }),
                );

                fx_card(
                    ui,
                    78.0,
                    Box::new(|ui| {
                        ui.horizontal(|ui| {
                            led_dot(ui, c.mod2_on, ACCENT_FX);
                            ui.label(
                                egui::RichText::new("MOD 2")
                                    .size(9.5)
                                    .strong()
                                    .color(ACCENT_FX),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    const OPTS: [(&str, Mod2Type); 7] = [
                                        ("Off", Mod2Type::Off),
                                        ("Chorus", Mod2Type::Chorus),
                                        ("Flanger", Mod2Type::Flanger),
                                        ("Phaser", Mod2Type::Phaser),
                                        ("Vibe", Mod2Type::Vibe),
                                        ("Ensemble", Mod2Type::Ensemble),
                                        ("Spin", Mod2Type::Spin),
                                    ];
                                    let mut kind = match MOD2[c.mod2_sel.min(5)].engine {
                                        Some(k) if c.mod2_on => k,
                                        _ => Mod2Type::Off,
                                    };
                                    if modern_select(
                                        ui,
                                        "modern_mod2",
                                        &mut kind,
                                        &OPTS,
                                        96.0,
                                        ACCENT_FX,
                                    ) {
                                        c.mod2_on = kind != Mod2Type::Off;
                                        if let Some(i) =
                                            MOD2.iter().position(|m| m.engine == Some(kind))
                                        {
                                            c.mod2_sel = i;
                                        }
                                    }
                                },
                            );
                        });
                        ui.add_space(4.0);
                        spaced_knob_row(ui, 2, 50.0, |ui| {
                            arc_knob(
                                ui,
                                "Rate",
                                &mut c.mod2_rate,
                                0.1,
                                10.0,
                                2.0,
                                "Hz",
                                ACCENT_FX,
                                24.0,
                                false,
                            );
                            arc_knob(
                                ui,
                                "Amt",
                                &mut c.mod2_amount,
                                0.0,
                                1.0,
                                0.35,
                                "ten",
                                ACCENT_FX,
                                24.0,
                                morph,
                            );
                        });
                    }),
                );
            });
            ui.add_space(6.0);
            // Row 2: Delay & Amp/EQ
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                fx_card(
                    ui,
                    78.0,
                    Box::new(|ui| {
                        ui.horizontal(|ui| {
                            led_dot(ui, c.delay_on, ACCENT_FX);
                            if chip_button(ui, "DELAY", c.delay_on, ACCENT_FX).clicked() {
                                c.delay_on = !c.delay_on;
                            }
                            if chip_button(ui, "PP", c.ping_pong, ACCENT_FX).clicked() {
                                c.ping_pong = !c.ping_pong;
                            }
                            if chip_button(ui, "Ana", c.analog, ACCENT_FX).clicked() {
                                c.analog = !c.analog;
                            }
                        });
                        ui.add_space(4.0);
                        spaced_knob_row(ui, 2, 50.0, |ui| {
                            arc_knob(
                                ui,
                                "Fdbk",
                                &mut c.feedback,
                                0.0,
                                0.95,
                                0.35,
                                "%",
                                ACCENT_FX,
                                24.0,
                                false,
                            );
                            arc_knob(
                                ui,
                                "Mix",
                                &mut c.delay_mix,
                                0.0,
                                1.0,
                                0.25,
                                "%",
                                ACCENT_FX,
                                24.0,
                                morph,
                            );
                        });
                    }),
                );

                fx_card(
                    ui,
                    78.0,
                    Box::new(|ui| {
                        ui.horizontal(|ui| {
                            ui.set_height(20.0);
                            led_dot(ui, c.amp_on, ACCENT_FX);
                            ui.label(
                                egui::RichText::new("AMP / EQ")
                                    .size(9.5)
                                    .strong()
                                    .color(ACCENT_FX),
                            );
                        });
                        ui.add_space(4.0);
                        spaced_knob_row(ui, 4, 50.0, |ui| {
                            let mut turned = false;
                            turned |= arc_knob(
                                ui,
                                "Low",
                                &mut c.bass,
                                -15.0,
                                15.0,
                                0.0,
                                "dB",
                                ACCENT_FX,
                                22.0,
                                false,
                            );
                            turned |= arc_knob(
                                ui, "Mid", &mut c.mid, -15.0, 15.0, 0.0, "dB", ACCENT_FX, 22.0,
                                false,
                            );
                            turned |= arc_knob(
                                ui,
                                "High",
                                &mut c.treble,
                                -15.0,
                                15.0,
                                0.0,
                                "dB",
                                ACCENT_FX,
                                22.0,
                                false,
                            );
                            turned |= arc_knob(
                                ui,
                                "Drv",
                                &mut c.drive,
                                0.0,
                                1.0,
                                0.0,
                                "%",
                                ACCENT_FX,
                                22.0,
                                morph,
                            );
                            // the bay has no Amp ON button: turning a knob switches the unit on
                            c.amp_on |= turned;
                        });
                    }),
                );
            });
            ui.add_space(6.0);
            // Row 3: Comp (with GR Meter) & Reverb (with 3x2 Room Grid)
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                fx_card(
                    ui,
                    90.0,
                    Box::new(|ui| {
                        ui.horizontal(|ui| {
                            led_dot(ui, c.comp_on, ACCENT_FX);
                            if chip_button(ui, "COMP", c.comp_on, ACCENT_FX).clicked() {
                                c.comp_on = !c.comp_on;
                            }
                            if chip_button(ui, "Fast", c.comp_fast, ACCENT_FX).clicked() {
                                c.comp_fast = !c.comp_fast;
                            }
                        });
                        ui.horizontal(|ui| {
                            arc_knob(
                                ui,
                                "Amt",
                                &mut c.comp_amount,
                                0.0,
                                1.0,
                                0.25,
                                "%",
                                ACCENT_FX,
                                26.0,
                                false,
                            );
                        });
                    }),
                );

                fx_card(
                    ui,
                    90.0,
                    Box::new(|ui| {
                        ui.horizontal(|ui| {
                            led_dot(ui, c.reverb_on, ACCENT_FX);
                            ui.label(
                                egui::RichText::new("REVERB")
                                    .size(9.5)
                                    .strong()
                                    .color(ACCENT_FX),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    for (label, tone) in
                                        [("Bright", Tone::Bright), ("Dark", Tone::Dark)]
                                    {
                                        let on = c.rev_tone == tone;
                                        if chip_button(ui, label, on, ACCENT_FX).clicked() {
                                            c.rev_tone = if on { Tone::Normal } else { tone };
                                        }
                                    }
                                    if chip_button(ui, "Chor", c.rev_alt, ACCENT_FX).clicked() {
                                        c.rev_alt = !c.rev_alt;
                                    }
                                },
                            );
                        });
                        ui.add_space(3.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(ui.available_width(), 58.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                arc_knob(
                                    ui,
                                    "Mix",
                                    &mut c.reverb_mix,
                                    0.0,
                                    1.0,
                                    0.35,
                                    "ten",
                                    ACCENT_FX,
                                    26.0,
                                    morph,
                                );
                                let cell_w = ((inner_w - 76.0) / 3.0).clamp(44.0, 96.0);
                                egui::Grid::new("modern_rev_rooms")
                                    .num_columns(3)
                                    .spacing(Vec2::new(4.0, 4.0))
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
                                            let selected =
                                                REVERB[c.rev_sel.min(5)].engine == Some(m);
                                            let active = c.reverb_on && selected;
                                            let light = crate::modern_ui::theme::is_light_mode();
                                            let fill = if active {
                                                if light {
                                                    egui::Color32::from_rgb(209, 250, 229)
                                                } else {
                                                    crate::modern_ui::theme::dim_accent(
                                                        ACCENT_FX, 48,
                                                    )
                                                }
                                            } else {
                                                crate::modern_ui::theme::bg_surface_2()
                                            };
                                            let stroke = if active {
                                                ACCENT_FX
                                            } else {
                                                crate::modern_ui::theme::border_subtle()
                                            };
                                            let txt = if active {
                                                if light {
                                                    egui::Color32::from_rgb(6, 95, 70)
                                                } else {
                                                    crate::modern_ui::theme::TEXT_PRIMARY
                                                }
                                            } else {
                                                crate::modern_ui::theme::text_secondary()
                                            };
                                            if ui
                                                .add_sized(
                                                    [cell_w, 22.0],
                                                    egui::Button::new(
                                                        egui::RichText::new(lbl)
                                                            .size(10.0)
                                                            .strong()
                                                            .color(txt),
                                                    )
                                                    .fill(fill)
                                                    .stroke(egui::Stroke::new(1.0_f32, stroke))
                                                    .corner_radius(egui::CornerRadius::same(5)),
                                                )
                                                .clicked()
                                            {
                                                // the lit room switches the reverb off
                                                c.reverb_on = !active;
                                                c.rev_sel = REVERB
                                                    .iter()
                                                    .position(|r| r.engine == Some(m))
                                                    .unwrap_or(c.rev_sel);
                                            }
                                            if i % 3 == 2 {
                                                ui.end_row();
                                            }
                                        }
                                    });
                            },
                        );
                    }),
                );
            });
        });
        if commit(state, audio, fx_slot, c) {
            modern.dirty = true;
        }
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
