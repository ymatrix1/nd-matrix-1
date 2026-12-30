//! Effects & Master rack bay (Emerald): Mod 1/2, Amp/EQ, Delay, Comp, Reverb room grid.
//!
//! Every control shows and edits the chain of the selected tab (`fx_ui.chains[slot]`) and sends
//! only the `FxEdit`s it changes (`commit`).

use super::effects_units as units;
use super::{bay_card, spaced_knob_row};
use crate::audio::{AudioHandle, FxEdit};
use crate::modern_ui::components::{classify, Class};
use crate::modern_ui::fx_focus::{follow_layer, modern_fx_slot};
use crate::modern_ui::fx_modes;
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::theme::accent_fx;
use crate::modern_ui::theme::tokens;
use crate::modern_ui::widgets::{arc_knob, chip_button, led_dot, modern_select, power_button};
use crate::panel::ui_state::fx::{ChainUi, Tone, Unit, MOD1, MOD2, REVERB};
use crate::panel::Stage4PanelState;
use egui::{Ui, Vec2};
use nord_core::fx::{AmpCabinet, Mod1Type, Mod2Type, ReverbModel};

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
    if let Some(pressed) = modern.kb.take_pressed() {
        let ui = &mut state.fx_ui;
        follow_layer(
            &mut state.fx_focus,
            &mut ui.piano_b,
            &mut ui.synth_layer,
            pressed,
        );
    }
    let morph = modern.morph_assign_source.is_some();
    bay_card(ui, accent_fx(), |ui| {
        ui.horizontal(|ui| {
            let mut rack_on = fx_modes::racks_on(state);
            if power_button(ui, &mut rack_on, accent_fx())
                .on_hover_text("Layer Effects ON: off bypasses all effects of every layer (effect state is kept)")
                .clicked()
            {
                let edits = fx_modes::set_racks(state, rack_on);
                fx_modes::send_edits(state, audio, edits);
                modern.dirty = true;
            }
            ui.label(egui::RichText::new("EFFECTS").size(10.5).strong().color(
                if fx_modes::racks_on(state) {
                    accent_fx()
                } else {
                    crate::modern_ui::theme::text_muted()
                },
            ));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if chip_button(
                    ui,
                    "Grp S",
                    state.fx_focus == fx_modes::TAB_GRP_S,
                    accent_fx(),
                )
                .clicked()
                {
                    send_tab(state, audio, fx_modes::TAB_GRP_S);
                }
                if chip_button(
                    ui,
                    "Grp P",
                    state.fx_focus == fx_modes::TAB_GRP_P,
                    accent_fx(),
                )
                .clicked()
                {
                    send_tab(state, audio, fx_modes::TAB_GRP_P);
                }
                ui.add_space(4.0);
                // Exact 132x22 segmented [ Pno | Org | Syn | Glb ] capsule (pixel-matched to Grp P / Grp S height)
                let (cap_rect, _) =
                    ui.allocate_exact_size(Vec2::new(132.0, 22.0), egui::Sense::hover());
                ui.painter().rect(
                    cap_rect,
                    crate::modern_ui::theme::corner(5),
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
                            crate::modern_ui::theme::corner(4),
                            crate::modern_ui::theme::bg_surface_3(),
                        );
                    } else if resp.hovered() {
                        ui.painter().rect_filled(
                            seg,
                            crate::modern_ui::theme::corner(4),
                            crate::modern_ui::theme::bg_surface_2(),
                        );
                    }
                    let txt = if active {
                        crate::modern_ui::theme::text_primary()
                    } else {
                        crate::modern_ui::theme::text_muted()
                    };
                    ui.painter().text(
                        seg.center(),
                        egui::Align2::CENTER_CENTER,
                        if idx == 2 && active {
                            ["Syn A", "Syn B", "Syn C"][usize::from(state.fx_ui.synth_layer.min(2))]
                        } else {
                            lbl
                        },
                        egui::FontId::proportional(9.5),
                        txt,
                    );
                    let resp = if idx == 0 {
                        resp.on_hover_text("Shift + click: LAYER FX OFF (all layer effects off)")
                    } else {
                        resp
                    };
                    if resp.clicked() {
                        if idx == 0 && ui.input(|i| i.modifiers.shift) {
                            let edits = fx_modes::layer_fx_off(state);
                            fx_modes::send_edits(state, audio, edits);
                            modern.dirty = true;
                            continue;
                        }
                        if idx == 2 && state.fx_focus == 2 {
                            state.fx_ui.synth_layer = (state.fx_ui.synth_layer + 1) % 3;
                        }
                        send_tab(state, audio, idx);
                    }
                }
            });
        });
        ui.separator();

        // Greyed and not editable while bypassed: an edit then would be lost when the saved
        // Delay / Reverb values come back on switch-on.
        let racks_on = fx_modes::racks_on(state);
        let fx_slot = modern_fx_slot(state.fx_focus, state.fx_ui.piano_b, state.fx_ui.synth_layer);
        let mut taps = std::mem::take(&mut state.fx_ui.delay_taps);
        let global = [Unit::Delay, Unit::Comp, Unit::Reverb].map(|u| state.fx_ui.global_of(u));
        // GLOBAL presses apply after `commit`, which owns the chain being edited.
        let mut toggle_global: Option<Unit> = None;
        let mut c = state.fx_ui.chains[usize::from(fx_slot)].clone();
        ui.add_enabled_ui(racks_on, |ui| {
            let gap = 8.0_f32;
            let card_w = ((ui.available_width() - gap) * 0.5).max(228.0);
            // the card adds its 8 pt margins and 1 pt border on both sides
            let inner_w = (card_w - 18.0).max(210.0);
            // Returns the height of the body alone, without the row's minimum.
            let fx_card = |ui: &mut Ui, min_h: f32, body: Box<dyn FnOnce(&mut Ui) + '_>| -> f32 {
                let fill = if crate::modern_ui::theme::studio_light() {
                    egui::Color32::from_rgb(241, 245, 249)
                } else {
                    crate::modern_ui::theme::colors().panel
                };
                egui::Frame::NONE
                    .fill(fill)
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        crate::modern_ui::theme::border_subtle(),
                    ))
                    .corner_radius(crate::modern_ui::theme::corner(6))
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(inner_w);
                            let top = ui.cursor().top();
                            ui.set_min_height(min_h);
                            body(ui);
                            ui.cursor().top() - top - ui.spacing().item_spacing.y
                        })
                        .inner
                    })
                    .inner
            };

            // Row 1: Mod 1 & Mod 2
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                let min_h = units::row_height(ui, 1, 78.0);
                let left = fx_card(
                    ui,
                    min_h,
                    Box::new(|ui| {
                        ui.horizontal(|ui| {
                            led_dot(ui, c.mod1_on, accent_fx());
                            ui.label(
                                egui::RichText::new("MOD 1")
                                    .size(9.5)
                                    .strong()
                                    .color(accent_fx()),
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
                                    // room for VAR and MST CLK, so a narrow card (large
                                    // text) does not push them over the title
                                    let width = (ui.available_width() - 106.0).clamp(72.0, 96.0);
                                    let mut kind = match MOD1[c.mod1_sel.min(5)].engine {
                                        Some(k) if c.mod1_on => k,
                                        _ => Mod1Type::Off,
                                    };
                                    if modern_select(
                                        ui,
                                        "modern_mod1",
                                        &mut kind,
                                        &OPTS,
                                        width,
                                        accent_fx(),
                                    ) {
                                        c.mod1_on = kind != Mod1Type::Off;
                                        if let Some(i) =
                                            MOD1.iter().position(|m| m.engine == Some(kind))
                                        {
                                            c.mod1_sel = i;
                                        }
                                    }
                                    units::mod1_shift(ui, &mut c);
                                },
                            );
                        });
                        ui.add_space(4.0);
                        spaced_knob_row(ui, 2, 50.0, |ui| {
                            units::mod1_rate_knob(ui, &mut c, morph);
                            arc_knob(
                                ui,
                                "Amt",
                                &mut c.mod1_amount,
                                0.0,
                                1.0,
                                0.0,
                                "ten",
                                accent_fx(),
                                tokens::KNOB_SMALL,
                                morph,
                            );
                        });
                    }),
                );

                let right = fx_card(
                    ui,
                    min_h,
                    Box::new(|ui| {
                        ui.horizontal(|ui| {
                            led_dot(ui, c.mod2_on, accent_fx());
                            ui.label(
                                egui::RichText::new("MOD 2")
                                    .size(9.5)
                                    .strong()
                                    .color(accent_fx()),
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
                                        accent_fx(),
                                    ) {
                                        c.mod2_on = kind != Mod2Type::Off;
                                        if let Some(i) =
                                            MOD2.iter().position(|m| m.engine == Some(kind))
                                        {
                                            c.mod2_sel = i;
                                        }
                                    }
                                    if chip_button(ui, "Var", c.mod2_variation, accent_fx())
                                        .clicked()
                                    {
                                        c.mod2_variation = !c.mod2_variation;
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
                                accent_fx(),
                                tokens::KNOB_SMALL,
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
                                accent_fx(),
                                tokens::KNOB_SMALL,
                                morph,
                            );
                        });
                    }),
                );
                units::keep_row_height(ui, 1, left.max(right));
            });
            ui.add_space(6.0);
            // Row 2: Delay & Amp/EQ
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                let min_h = units::row_height(ui, 2, 78.0);
                let left = fx_card(
                    ui,
                    min_h,
                    Box::new(|ui| {
                        ui.horizontal(|ui| {
                            led_dot(ui, c.delay_on, accent_fx());
                            if chip_button(ui, "DELAY", c.delay_on, accent_fx()).clicked() {
                                c.delay_on = !c.delay_on;
                            }
                            if chip_button(ui, "PP", c.ping_pong, accent_fx()).clicked() {
                                c.ping_pong = !c.ping_pong;
                            }
                            if chip_button(ui, "Ana", c.analog, accent_fx()).clicked() {
                                c.analog = !c.analog;
                            }
                            if chip_button(ui, "Glob", global[0].is_some(), accent_fx()).clicked() {
                                toggle_global = Some(Unit::Delay);
                            }
                            units::tap_button(ui, &mut c, &mut taps);
                        });
                        units::delay_shift_row(ui, &mut c);
                        ui.add_space(4.0);
                        spaced_knob_row(ui, 3, 50.0, |ui| {
                            units::tempo_knob(ui, &mut c, morph);
                            arc_knob(
                                ui,
                                "Fdbk",
                                &mut c.feedback,
                                0.0,
                                0.95,
                                0.35,
                                "%",
                                accent_fx(),
                                tokens::KNOB_SMALL,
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
                                accent_fx(),
                                tokens::KNOB_SMALL,
                                morph,
                            );
                        });
                    }),
                );

                let right = fx_card(
                    ui,
                    min_h,
                    Box::new(|ui| {
                        ui.horizontal(|ui| {
                            ui.set_height(tokens::CHIP_MIN.y);
                            led_dot(ui, c.amp_on, accent_fx());
                            if chip_button(ui, "AMP / EQ", c.amp_on, accent_fx()).clicked() {
                                c.amp_on = !c.amp_on;
                            }
                        });
                        // its own row, level with the Delay card's, so the knobs of both line up
                        ui.horizontal(|ui| units::amp_model_row(ui, &mut c, fx_slot == 0));
                        ui.add_space(4.0);
                        // LP 24 / HP 24 take the Mid knob as RES and FREQ as the cutoff (p.52).
                        let filter =
                            matches!(c.cabinet, AmpCabinet::LpFilter | AmpCabinet::HpFilter);
                        let mut turned = false;
                        let tone = |ui: &mut Ui, c: &mut ChainUi| {
                            let mut t = units::eq_knob(ui, "Low", &mut c.bass);
                            t |= if filter {
                                arc_knob(
                                    ui,
                                    "Res",
                                    &mut c.res,
                                    0.0,
                                    1.0,
                                    0.0,
                                    "ten",
                                    accent_fx(),
                                    tokens::KNOB_SMALL,
                                    false,
                                )
                            } else {
                                units::eq_knob(ui, "Mid", &mut c.mid)
                            };
                            t | units::eq_knob(ui, "High", &mut c.treble)
                        };
                        let drive = |ui: &mut Ui, c: &mut ChainUi| {
                            let t = units::freq_knob(ui, c, morph);
                            t | units::drive_knob(ui, c, morph)
                        };
                        if ui.available_width() >= 280.0 {
                            spaced_knob_row(ui, 5, 50.0, |ui| {
                                turned |= tone(ui, &mut c);
                                turned |= drive(ui, &mut c);
                            });
                        } else {
                            spaced_knob_row(ui, 3, 50.0, |ui| turned |= tone(ui, &mut c));
                            spaced_knob_row(ui, 2, 50.0, |ui| turned |= drive(ui, &mut c));
                        }
                        // turning a knob switches the unit on, so it is heard
                        c.amp_on |= turned;
                    }),
                );
                units::keep_row_height(ui, 2, left.max(right));
            });
            ui.add_space(6.0);
            // Row 3: Comp (with GR Meter) & Reverb (with 3x2 Room Grid)
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                let min_h = units::row_height(ui, 3, 90.0);
                let left = fx_card(
                    ui,
                    min_h,
                    Box::new(|ui| {
                        ui.horizontal(|ui| {
                            led_dot(ui, c.comp_on, accent_fx());
                            if chip_button(ui, "COMP", c.comp_on, accent_fx()).clicked() {
                                c.comp_on = !c.comp_on;
                            }
                            if chip_button(ui, "Fast", c.comp_fast, accent_fx()).clicked() {
                                c.comp_fast = !c.comp_fast;
                            }
                            if chip_button(ui, "Glob", global[1].is_some(), accent_fx()).clicked() {
                                toggle_global = Some(Unit::Comp);
                            }
                        });
                        ui.add_space(4.0);
                        spaced_knob_row(ui, 1, 50.0, |ui| {
                            arc_knob(
                                ui,
                                "Amt",
                                &mut c.comp_amount,
                                0.0,
                                1.0,
                                0.25,
                                "%",
                                accent_fx(),
                                tokens::KNOB_SMALL,
                                false,
                            );
                        });
                    }),
                );

                let right = fx_card(
                    ui,
                    min_h,
                    Box::new(|ui| {
                        ui.horizontal(|ui| {
                            led_dot(ui, c.reverb_on, accent_fx());
                            ui.label(
                                egui::RichText::new("REVERB")
                                    .size(9.5)
                                    .strong()
                                    .color(accent_fx()),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    for (label, tone) in
                                        [("Bright", Tone::Bright), ("Dark", Tone::Dark)]
                                    {
                                        let on = c.rev_tone == tone;
                                        if chip_button(ui, label, on, accent_fx()).clicked() {
                                            c.rev_tone = if on { Tone::Normal } else { tone };
                                        }
                                    }
                                    if chip_button(ui, "Chor", c.rev_alt, accent_fx()).clicked() {
                                        c.rev_alt = !c.rev_alt;
                                    }
                                    if chip_button(ui, "Glob", global[2].is_some(), accent_fx())
                                        .clicked()
                                    {
                                        toggle_global = Some(Unit::Reverb);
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
                                    accent_fx(),
                                    tokens::KNOB_SMALL,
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
                                            let light = crate::modern_ui::theme::studio_light();
                                            let fill = if active {
                                                if light {
                                                    egui::Color32::from_rgb(209, 250, 229)
                                                } else {
                                                    crate::modern_ui::theme::dim_accent(
                                                        accent_fx(),
                                                        48,
                                                    )
                                                }
                                            } else {
                                                crate::modern_ui::theme::bg_surface_2()
                                            };
                                            let stroke = if active {
                                                accent_fx()
                                            } else {
                                                crate::modern_ui::theme::border_subtle()
                                            };
                                            let txt = if active {
                                                if light {
                                                    egui::Color32::from_rgb(6, 95, 70)
                                                } else {
                                                    crate::modern_ui::theme::raw_text()
                                                }
                                            } else {
                                                crate::modern_ui::theme::text_secondary()
                                            };
                                            let cell = ui.add_sized(
                                                [cell_w, 22.0],
                                                egui::Button::new(
                                                    egui::RichText::new(lbl)
                                                        .size(10.0)
                                                        .strong()
                                                        .color(txt),
                                                )
                                                .fill(fill)
                                                .stroke(egui::Stroke::new(1.0_f32, stroke))
                                                .corner_radius(crate::modern_ui::theme::corner(5)),
                                            );
                                            classify(ui, &cell, Class::Chip);
                                            if cell.clicked() {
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
                units::keep_row_height(ui, 3, left.max(right));
            });
        });
        state.fx_ui.delay_taps = taps;
        if commit(state, audio, fx_slot, c) {
            modern.dirty = true;
        }
        if let Some(unit) = toggle_global {
            let edits = state.fx_ui.toggle_global(unit, usize::from(fx_slot));
            fx_modes::send_edits(state, audio, edits);
            modern.dirty = true;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bottom edge of each effect card, in painting order.
    fn card_bottoms(width: f32) -> Vec<f32> {
        let ctx = egui::Context::default();
        let (audio, _rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let card = egui::Color32::from_rgba_unmultiplied(11, 14, 20, 185);
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(width, 900.0),
            )),
            ..Default::default()
        };
        let mut frame = || {
            ctx.run(input(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    render_effects_bay(ui, &mut state, &mut modern, &audio);
                });
            })
        };
        frame();
        frame();
        frame()
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(r) if r.fill == card => Some(r.rect.bottom()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_two_cards_of_a_row_end_on_one_line() {
        // Wide: Amp / EQ in one knob row. Narrow: in two, so it is the taller card.
        for width in [800.0, 500.0] {
            let bottoms = card_bottoms(width);
            assert_eq!(bottoms.len(), 6, "{width}");
            for row in bottoms.chunks(2) {
                assert!((row[0] - row[1]).abs() < 0.5, "{width}: {bottoms:?}");
            }
        }
    }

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
