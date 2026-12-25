//! 1:1 Baked HTML/CSS Hardware Panel View (`panel_plate_2x.png` + `panel_layout.json`).
//!
//! Renders the exact offline-baked `nd matrix 1` deck with interactive sprites, LEDs,
//! live OLEDs, and an 88-key keybed wired to `AudioHandle` / `Stage4PanelState`.

use super::baked_sync;
use super::prelude::*;
use crate::audio::PianoEdit;
use crate::baked::BakedPanelAssets;
use crate::baked_sharp;
use crate::panel::ui_state::fx::ChainUi;
use egui::{pos2, vec2, Color32, Id, Rect, Sense, Ui};
use nord_core::fx::mod1_rate_hz_of_norm;

/// Apply a user edit on baked knob `idx` (`0..=30`) to `Stage4PanelState` and dispatch its
/// corresponding real-time `AudioCommand` / `ProgramUi` / `SynthUi` edit.
pub(crate) fn apply_baked_knob(
    idx: usize,
    val: f32,
    delta: f32,
    shift: bool,
    state: &mut Stage4PanelState,
    audio_handle: &AudioHandle,
) {
    match idx {
        0 => {
            state.master_volume = val;
            audio_handle.send_command(AudioCommand::SetMasterVolume(val));
        }
        1 => {
            state.rotary_drive = val;
            audio_handle.send_command(AudioCommand::SetRotaryDrive(val));
        }
        2 => {
            let steps = (delta * 8.0).trunc() as i32;
            if steps != 0 {
                // MODEL dial: the next piano of the chosen type, or the next type without a bank.
                if !super::piano_models::model_step(state, steps > 0) {
                    let n = baked_sync::PIANO.len() as i32;
                    let at = baked_sync::PIANO.iter().position(|c| *c == state.piano_cat);
                    let next = (at.unwrap_or(0) as i32 + steps).rem_euclid(n) as usize;
                    state.piano_cat = baked_sync::PIANO[next];
                    audio_handle
                        .send_command(AudioCommand::Piano(PianoEdit::Category(state.piano_cat)));
                }
            }
        }
        3 => {
            let steps = (delta * 8.0).trunc() as i32;
            if steps != 0 {
                for cmd in state.edit_program(|p| p.dial(steps, shift)) {
                    audio_handle.send_command(cmd);
                }
            }
        }
        4..=6 => {
            let dial_idx = idx - 4;
            state.synth_ui.dial_acc[dial_idx] += delta * 6.0;
            let steps = state.synth_ui.dial_acc[dial_idx].trunc();
            state.synth_ui.dial_acc[dial_idx] -= steps;
            if steps != 0.0 {
                state.synth_ui.turn_dial(dial_idx, steps as i32, shift);
                for e in state.synth_ui.take_edits() {
                    audio_handle.send_command(AudioCommand::Synth(e));
                }
            }
        }
        7..=14 => {
            if let Some(knob) = baked_sync::synth_knob(idx) {
                state.synth_ui.knob_input(knob, val);
                for e in state.synth_ui.take_edits() {
                    audio_handle.send_command(AudioCommand::Synth(e));
                }
            }
        }
        15 => {
            let edit = baked_sync::set_filter(state, true, val);
            audio_handle.send_command(AudioCommand::Synth(edit));
        }
        16 => {
            let edit = baked_sync::set_filter(state, false, val);
            audio_handle.send_command(AudioCommand::Synth(edit));
        }
        17..=30 => baked_sync::edit_chain(state, audio_handle, |c| set_fx_knob(c, idx, val)),
        _ => {}
    }
}

/// Puts the effects knob `idx` (`17..=30`) of chain `c` at position `val`.
fn set_fx_knob(c: &mut ChainUi, idx: usize, val: f32) {
    match idx {
        17 => c.mod1_rate = mod1_rate_hz_of_norm(c.mod1_selected(), val),
        18 => c.mod1_amount = val,
        19 => c.mod2_rate = baked_sync::mod2_hz(val),
        20 => c.mod2_amount = val,
        21 => c.drive = val,
        22 => c.mid_freq = baked_sync::mid_hz(val),
        23 => c.bass = baked_sync::eq_db(val),
        24 => c.mid = baked_sync::eq_db(val),
        25 => c.treble = baked_sync::eq_db(val),
        26 => c.tempo_ms = baked_sync::delay_ms(val),
        27 => c.feedback = val,
        28 => c.delay_mix = val,
        29 => c.comp_amount = val,
        30 => c.reverb_mix = val,
        _ => {}
    }
    // As in the EDITOR view: an Amp / EQ knob switches the unit on, else it would do nothing.
    c.amp_on |= (21..=25).contains(&idx);
}

fn norm_rect(x: f32, y: f32, w: f32, h: f32, container: Rect) -> Rect {
    Rect::from_min_size(
        pos2(
            container.left() + x * container.width(),
            container.top() + y * container.height(),
        ),
        vec2(w * container.width(), h * container.height()),
    )
}

/// Active diameter of a knob in plate pixels. VERIFIED: covers the drawn cap (54 to 56 px sprites
/// with a soft edge) and is smaller than the least distance between two knobs in
/// `panel_layout.json` (55), checked by `active_areas_cover_what_is_drawn`.
const KNOB_HIT: f32 = 50.0;
/// Active margin around a button in plate pixels.
const BUTTON_MARGIN: f32 = 4.0;
/// Width and height of the active area over a selector's printed name, in plate pixels.
/// ASSUMED: read off the plate; the longest name is ELECTRIC.
const NAME_W: f32 = 46.0;
const NAME_H: f32 = 10.0;

/// One frame of the released pitch stick on its way to the centre; `false` once it rests there.
fn spring_back(stick: &mut f32) -> bool {
    if *stick == 0.0 {
        return false;
    }
    *stick *= 0.5;
    if stick.abs() < 1e-3 {
        *stick = 0.0;
    }
    true
}

/// MIDI pitch bend of a stick position `-1..=1`; the centre is 8192.
fn bend_value(stick: f32) -> u16 {
    (((stick + 1.0) * 8192.0).round() as u16).min(16383)
}

/// Id of the plate rectangle of the last frame.
fn plate_id() -> Id {
    Id::new("ns4_baked_plate_rect")
}

/// The visible part of the plate in the last frame, `None` before the first one.
pub fn shown_plate(ctx: &egui::Context) -> Option<Rect> {
    ctx.data(|d| d.get_temp(plate_id()))
}

/// Width over height of the plate. VERIFIED: `chassis_px` of `assets/baked/panel_layout.json`,
/// checked by `aspect_is_the_layouts`.
pub fn aspect() -> f32 {
    2632.0 / 650.0
}

/// Draw the 1:1 baked hardware panel fitted to `ui.available_size()`.
pub fn render_baked_panel(ui: &mut Ui, state: &mut Stage4PanelState, audio_handle: &AudioHandle) {
    let mut assets = BakedPanelAssets::get_or_load(ui.ctx());
    let cw = assets.layout.chassis_px.width.max(1) as f32;
    let ch = assets.layout.chassis_px.height.max(1) as f32;
    let aspect = cw / ch;

    let (view, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    // Before any control is registered, so the controls win over the pan drag surface.
    state
        .baked_zoom
        .update(ui, view, aspect, &assets.layout.bays);
    // On whole pixels, so the pixel-exact copies are drawn one to one.
    let ppp = ui.ctx().pixels_per_point();
    let max_side = ui.input(|i| i.max_texture_side);
    let plate_rect = baked_sharp::snap(state.baked_zoom.plate_rect(view, aspect), ppp);
    assets.sharp = baked_sharp::Want::new(plate_rect, view, ppp, max_side)
        .and_then(|want| baked_sharp::get(ui.ctx(), want));
    ui.set_clip_rect(ui.clip_rect().intersect(view));
    // The bar aligns to the visible part of the plate.
    ui.ctx()
        .data_mut(|d| d.insert_temp(plate_id(), plate_rect.intersect(view)));
    let scale_x = plate_rect.width() / cw;

    let p = ui.painter().clone();
    assets.paint_plate(&p, plate_rect);
    state
        .baked_zoom
        .paint_hover(&p, plate_rect, &assets.layout.bays);

    // 1. Pitch Stick & Mod Wheel
    if let Some(r_pitch) = assets.layout.wheels.get("pitch_stick") {
        let rect = r_pitch.in_rect(plate_rect);
        let resp = ui
            .interact(rect, ui.id().with("baked_pitch"), Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        let moved = if resp.dragged() {
            state.pitch_stick = (state.pitch_stick + resp.drag_delta().x * 0.025).clamp(-1.0, 1.0);
            true
        } else {
            !resp.is_pointer_button_down_on() && spring_back(&mut state.pitch_stick)
        };
        if moved {
            audio_handle.send_keyboard_midi(MidiEvent::PitchBend {
                channel: 0,
                value: bend_value(state.pitch_stick),
            });
            ui.ctx().request_repaint();
        }
        let travel = rect.width() * 0.22 * state.pitch_stick;
        let center = rect.center() + vec2(travel, -travel * 0.17);
        // .pitch-stick-wood is 34x22 px + 14 px sprite padding on each side = 62x50 px.
        assets.paint_sprite_rotated(
            &p,
            "pitch_stick",
            center,
            vec2(62.0 * scale_x, 50.0 * scale_x),
            -0.174,
            Color32::WHITE,
        );
    }

    if let Some(r_mod) = assets.layout.wheels.get("mod_wheel") {
        let rect = r_mod.in_rect(plate_rect);
        let resp = ui
            .interact(rect, ui.id().with("baked_mod"), Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::ResizeVertical);
        let scroll_dy = if resp.hovered() {
            ui.input(|i| i.smooth_scroll_delta.y)
        } else {
            0.0
        };
        if resp.dragged() || scroll_dy.abs() > 0.1 {
            let delta = if resp.dragged() {
                -resp.drag_delta().y * 0.012
            } else {
                scroll_dy * 0.0025
            };
            state.mod_wheel = (state.mod_wheel + delta).clamp(0.0, 1.0);
            let val = (state.mod_wheel * 127.0).round() as u8;
            audio_handle.send_keyboard_midi(MidiEvent::ControlChange {
                channel: 0,
                controller: 1,
                value: val,
            });
        } else if resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                state.mod_wheel =
                    (1.0 - (pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
                let val = (state.mod_wheel * 127.0).round() as u8;
                audio_handle.send_keyboard_midi(MidiEvent::ControlChange {
                    channel: 0,
                    controller: 1,
                    value: val,
                });
            }
        }
        let mod_tilt: f32 = -0.174;
        // .mod-wheel-drum is 15x86 px + 14 px sprite padding on each side = 43x114 px.
        assets.paint_sprite_rotated(
            &p,
            "mod_wheel_drum",
            rect.center(),
            vec2(43.0 * scale_x, 114.0 * scale_x),
            mod_tilt,
            Color32::WHITE,
        );
        // Rolling stone-wheel ribs + recessed dimple along the tilted drum axis so the wheel
        // visibly rolls just like background-position in panel.js.
        let drum_h = 86.0 * scale_x;
        let drum_w = 13.0 * scale_x;
        let axis = vec2(-mod_tilt.sin(), mod_tilt.cos());
        let (sin, cos) = mod_tilt.sin_cos();
        let rib_pitch = 9.0 * scale_x;
        let phase = (-state.mod_wheel * 36.0 * scale_x).rem_euclid(rib_pitch);
        let half_h = drum_h * 0.44;
        let mut y_off = -half_h + phase;
        while y_off <= half_h {
            let t = y_off / half_h;
            let alpha = ((1.0 - t * t).max(0.0) * 42.0) as u8;
            let rc = rect.center() + axis * y_off;
            let hw = drum_w * 0.42;
            p.line_segment(
                [rc - vec2(hw * cos, hw * sin), rc + vec2(hw * cos, hw * sin)],
                egui::Stroke::new(1.0 * scale_x, Color32::from_black_alpha(alpha)),
            );
            y_off += rib_pitch;
        }
        let along = (0.24 - state.mod_wheel * 0.62) * drum_h;
        let dimple_center = rect.center() + axis * along;
        let rx = 5.0 * scale_x;
        let ry = 5.5 * scale_x;
        p.circle_filled(
            dimple_center + vec2(0.0, 0.8 * scale_x),
            rx.max(ry),
            Color32::from_white_alpha(75),
        );
        p.circle_filled(
            dimple_center,
            rx.max(ry) * 0.92,
            Color32::from_rgba_unmultiplied(30, 40, 58, 210),
        );
        p.circle_filled(
            dimple_center + vec2(0.8 * scale_x, -0.6 * scale_x),
            rx * 0.55,
            Color32::from_white_alpha(60),
        );
    }

    // 2. Knobs & Encoders
    let knob_vals_id = Id::new("ns4_baked_knob_vals");
    for k in &assets.layout.knobs {
        let rect = norm_rect(k.x, k.y, k.w, k.h, plate_rect);
        let hit_size = KNOB_HIT * scale_x;
        let hit_rect = Rect::from_center_size(rect.center(), vec2(hit_size, hit_size));
        let resp = ui
            .interact(
                hit_rect,
                ui.id().with(("bk", k.index)),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(egui::CursorIcon::ResizeVertical);
        // The panel state is the truth (program loads, host automation, the Modern view); only a
        // knob without a state field keeps its position in the egui context.
        let mut val = baked_sync::knob_value(k.index, state).unwrap_or_else(|| {
            ui.ctx().data(|d| {
                d.get_temp::<f32>(knob_vals_id.with(k.index))
                    .unwrap_or(k.default_value)
            })
        });
        let scroll_dy = if resp.hovered() {
            ui.input(|i| i.smooth_scroll_delta.y)
        } else {
            0.0
        };
        if resp.dragged() || scroll_dy.abs() > 0.1 {
            let delta = if resp.dragged() {
                -resp.drag_delta().y * 0.007
            } else {
                scroll_dy * 0.0018
            };
            val = if k.encoder {
                val + delta
            } else {
                (val + delta).clamp(0.0, 1.0)
            };
            ui.ctx()
                .data_mut(|d| d.insert_temp(knob_vals_id.with(k.index), val));
            let shift = ui.input(|i| i.modifiers.shift);
            // Accumulate small encoder drags so every tick steps cleanly (Program & Piano encoders).
            let enc_delta = if k.index == 2 || k.index == 3 {
                let acc_id = Id::new("ns4_baked_enc_acc").with(k.index);
                let mut acc = ui.ctx().data(|d| d.get_temp::<f32>(acc_id).unwrap_or(0.0));
                acc += delta;
                let whole = (acc * 8.0).trunc() / 8.0;
                acc -= whole;
                ui.ctx().data_mut(|d| d.insert_temp(acc_id, acc));
                whole
            } else {
                delta
            };
            apply_baked_knob(k.index, val, enc_delta, shift, state, audio_handle);
        }
        let angle = if k.encoder {
            val * std::f32::consts::TAU
        } else {
            (-135.0 + val * 270.0).to_radians()
        };
        let (sprite, sprite_px) = if k.encoder {
            ("knob_encoder_cap", 54.0)
        } else {
            ("knob_pot_cap", 56.0)
        };
        let size = vec2(sprite_px * scale_x, sprite_px * scale_x);
        let tint = if resp.hovered() || resp.dragged() {
            Color32::WHITE
        } else {
            Color32::from_gray(244)
        };
        // Fixed top-left light -> bottom-right drop shadow (never rotates with the knob cap).
        let shadow_r = (if k.encoder { 13.0 } else { 14.0 }) * scale_x;
        p.circle_filled(
            rect.center() + vec2(0.0, 2.8 * scale_x),
            shadow_r * 1.05,
            Color32::from_black_alpha(60),
        );
        p.circle_filled(
            rect.center() + vec2(0.0, 1.8 * scale_x),
            shadow_r * 0.96,
            Color32::from_black_alpha(110),
        );
        assets.paint_sprite_rotated(&p, sprite, rect.center(), size, angle, tint);
        if k.encoder {
            let dot_r = 8.0 * scale_x;
            let (s, c) = (angle - std::f32::consts::FRAC_PI_2).sin_cos();
            p.circle_filled(
                rect.center() + vec2(c * dot_r, s * dot_r),
                1.6 * scale_x,
                Color32::from_rgba_unmultiplied(53, 224, 232, 210),
            );
        }
    }

    // Load / initialize live LED states and triangular matrix states from HTML/CSS defaults
    let leds_id = Id::new("ns4_baked_leds");
    let mut led_states: Vec<(bool, String)> = ui.ctx().data(|d| {
        d.get_temp::<Vec<(bool, String)>>(leds_id)
            .filter(|v| v.len() == assets.layout.leds.len())
            .unwrap_or_else(|| {
                assets
                    .layout
                    .leds
                    .iter()
                    .map(|l| (l.on, l.color.clone()))
                    .collect()
            })
    });
    let tris_id = Id::new("ns4_baked_tris");
    let mut tri_states: Vec<bool> = ui.ctx().data(|d| {
        d.get_temp::<Vec<bool>>(tris_id)
            .filter(|v| v.len() == assets.layout.tris.len())
            .unwrap_or_else(|| assets.layout.tris.iter().map(|t| t.on).collect())
    });

    // Keep ProgramUi clock ticked so ARM-verified OLED popups (Octave Shift, Transpose, etc.) work
    state.program_ui.now_ms = (ui.input(|i| i.time) * 1000.0) as u32;
    if state.program_ui.popups.is_showing(state.program_ui.now_ms) {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
    }

    // Selector triangles with the names printed beside them: a click chooses that value. Before the
    // buttons, which win where the areas meet.
    for t in &assets.layout.tris {
        let r = norm_rect(t.x, t.y, t.w, t.h, plate_rect).expand(2.5 * scale_x);
        let (name_w, name_h) = (NAME_W * scale_x, NAME_H * scale_x);
        let hit = match t.dir.as_str() {
            "left" => Rect::from_min_max(r.min - vec2(name_w, 0.0), r.max),
            "right" => Rect::from_min_max(r.min, r.max + vec2(name_w, 0.0)),
            "up" => Rect::from_min_max(r.min - vec2(0.0, name_h), r.max),
            _ => Rect::from_min_max(r.min, r.max + vec2(0.0, name_h)),
        };
        let resp = ui
            .interact(hit, ui.id().with(("bt", t.index)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            super::baked_buttons::pick_selector(
                &t.group,
                t.tri_idx,
                state,
                audio_handle,
                &assets,
                &mut tri_states,
            );
        }
    }

    // 3. Pill Buttons (all 97 buttons wired to real Stage4PanelState + AudioCommand + LEDs)
    let shift_key = ui.input(|i| i.modifiers.shift);
    for b in &assets.layout.buttons {
        let rect = norm_rect(b.x, b.y, b.w, b.h, plate_rect);
        let mut resp = ui
            .interact(
                rect.expand(BUTTON_MARGIN * scale_x),
                ui.id().with(("bb", b.index)),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if let Some(tip) = super::baked_buttons::button_tooltip(b.index, state) {
            resp = resp.on_hover_text(tip);
        }
        let down =
            resp.is_pointer_button_down_on() || (b.index == 53 && state.piano_ui.shift_latch);
        if super::baked_press::clicked(ui, b, &resp, shift_key, state, audio_handle) {
            super::baked_buttons::handle_baked_button_click(
                b,
                shift_key,
                state,
                audio_handle,
                &assets,
                &mut led_states,
                &mut tri_states,
            );
            ui.ctx()
                .data_mut(|d| d.insert_temp(tris_id, tri_states.clone()));
            ui.ctx()
                .data_mut(|d| d.insert_temp(leds_id, led_states.clone()));
        }
        let sprite = match (b.variant.as_str(), down) {
            ("grey", true) => "btn_grey_down",
            ("grey", false) => "btn_grey_up",
            ("accent", true) => "btn_accent_down",
            ("accent", false) => "btn_accent_up",
            (_, true) => "btn_black_down",
            (_, false) => "btn_black_up",
        };
        let tint = if resp.hovered() && !down {
            Color32::WHITE
        } else {
            Color32::from_gray(242)
        };
        if b.vertical {
            assets.paint_sprite_rotated(
                &p,
                sprite,
                rect.center(),
                vec2(rect.height() * 1.45, rect.width() * 1.75),
                std::f32::consts::FRAC_PI_2,
                tint,
            );
        } else {
            assets.paint_sprite(&p, sprite, rect.expand(4.0 * scale_x), tint);
        }
    }
    super::baked_buttons::sync_baked_leds(state, &assets, &mut led_states);
    baked_sync::sync_tris(state, &assets, &mut tri_states);
    ui.ctx()
        .data_mut(|d| d.insert_temp(tris_id, tri_states.clone()));
    ui.ctx()
        .data_mut(|d| d.insert_temp(leds_id, led_states.clone()));

    // 4. 7 Layer Faders + 11-LED Green Ladders
    for (idx, f) in assets.layout.faders.iter().enumerate() {
        let rect = f.in_rect(plate_rect);
        let resp = ui
            .interact(rect, ui.id().with(("bf", idx)), Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::ResizeVertical);
        let level_ref: &mut f32 = match idx {
            0 => &mut state.organ_a_level,
            1 => &mut state.organ_b_level,
            2 => &mut state.piano_a_level,
            3 => &mut state.piano_b_level,
            4 => &mut state.synth_a_level,
            5 => &mut state.synth_b_level,
            _ => &mut state.synth_c_level,
        };
        let scroll_dy = if resp.hovered() {
            ui.input(|i| i.smooth_scroll_delta.y)
        } else {
            0.0
        };
        let mut fader_changed = false;
        if resp.dragged() || resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                *level_ref = (1.0 - (pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
                fader_changed = true;
            }
        } else if scroll_dy.abs() > 0.1 {
            *level_ref = (*level_ref + scroll_dy * 0.002).clamp(0.0, 1.0);
            fader_changed = true;
        }
        let val = *level_ref;
        if fader_changed {
            let cmd = match idx {
                0 => AudioCommand::SetOrganLevel(val),
                1 => AudioCommand::SetOrganBLevel(val),
                2 => AudioCommand::SetPianoLevel(val),
                3 => AudioCommand::SetPianoBLevel(val),
                4 => AudioCommand::SetSynthLevel(val),
                5 => AudioCommand::SetSynthBLevel(val),
                _ => AudioCommand::SetSynthCLevel(val),
            };
            audio_handle.send_command(cmd);
        }
        let cy = rect.top() + (0.10 + (1.0 - val) * 0.80) * rect.height();
        let cap = Rect::from_center_size(
            pos2(rect.center().x, cy),
            vec2(28.0 * scale_x, 22.0 * scale_x),
        );
        assets.paint_sprite(&p, "fader_cap", cap, Color32::WHITE);

        // 11-segment green LED ladder using exact DOM rects from panel_layout.json
        let lit_segs = (val * 11.0).round() as usize;
        if let Some(segs) = assets.layout.fader_ladders.get(idx) {
            let mut sorted: Vec<Rect> = segs.iter().map(|s| s.in_rect(plate_rect)).collect();
            sorted.sort_by(|a, b| b.center().y.total_cmp(&a.center().y));
            for (seg_idx, sr) in sorted.into_iter().enumerate() {
                let on = seg_idx < lit_segs && val > 0.01;
                let col = if on { LED_GREEN } else { LED_OFF_WELL };
                p.rect_filled(sr, 0.8, col);
            }
        }
    }

    // 5. 9 Organ Drawbars + 8-LED Red Ladders
    let drawbar_white = [false, false, true, true, false, true, false, false, true];
    for (idx, d) in assets.layout.drawbars.iter().enumerate() {
        let rect = d.in_rect(plate_rect);
        let resp = ui
            .interact(rect, ui.id().with(("bd", idx)), Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::ResizeVertical);
        let slot = idx.min(8);
        let scroll_dy = if resp.hovered() {
            ui.input(|i| i.smooth_scroll_delta.y)
        } else {
            0.0
        };
        let mut drawbar_changed = false;
        if resp.dragged() || resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let n = ((pos.y - rect.top() - 12.0 * scale_x) / (rect.height() * 0.65))
                    .clamp(0.0, 1.0);
                let step = (n * 8.0).round() as u8;
                drawbar_changed = state.set_shown_drawbar(slot, step);
            }
        } else if scroll_dy.abs() > 0.1 {
            let cur = state.shown_drawbars()[slot] as i8;
            let delta = if scroll_dy > 0.0 { -1 } else { 1 };
            drawbar_changed = state.set_shown_drawbar(slot, (cur + delta).clamp(0, 8) as u8);
        }
        if drawbar_changed {
            for edit in state.drawbar_edits() {
                audio_handle.send_command(AudioCommand::Organ(edit));
            }
        }
        let step_u8 = state.shown_drawbars()[slot];
        let step = step_u8 as f32 / 8.0;
        let cy = rect.top() + (0.20 + step * 0.56) * rect.height();
        let cap = Rect::from_center_size(
            pos2(rect.center().x, cy),
            vec2(26.0 * scale_x, 62.0 * scale_x),
        );
        let sprite = if drawbar_white[slot] {
            "drawbar_white"
        } else {
            "drawbar_black"
        };
        assets.paint_sprite(&p, sprite, cap, Color32::WHITE);

        // 8-segment accent LED ladder using exact DOM rects inside the black LED column
        if let Some(segs) = assets.layout.drawbar_ladders.get(idx) {
            let mut sorted: Vec<Rect> = segs.iter().map(|s| s.in_rect(plate_rect)).collect();
            sorted.sort_by(|a, b| a.center().y.total_cmp(&b.center().y));
            for (seg_idx, sr) in sorted.into_iter().enumerate() {
                let on = (seg_idx as u8) < step_u8;
                let col = if on { LED_ACCENT } else { LED_OFF_WELL };
                p.rect_filled(sr, 0.8, col);
            }
        }
    }

    // 6. Active Hardware LEDs (live from ns4_baked_leds + MIDI activity)
    for (idx, led) in assets.layout.leds.iter().enumerate() {
        let (mut on, ref color_name) = led_states[idx];
        if led.id.as_deref() == Some("midi-led") && state.leds.midi_on() {
            on = true;
        }
        let r = norm_rect(led.x, led.y, led.w, led.h, plate_rect);
        let radius = (r.width().min(r.height()) * 0.46).max(1.5 / ppp);
        if on {
            let col = match color_name.as_str() {
                "green" => LED_GREEN,
                "amber" => LED_AMBER,
                _ => LED_ACCENT,
            };
            p.circle_filled(r.center(), radius * 2.1, col.gamma_multiply(0.14));
            p.circle_filled(r.center(), radius * 1.45, col.gamma_multiply(0.28));
            p.circle_filled(r.center(), radius, col);
            p.circle_filled(
                r.center() - vec2(radius * 0.25, radius * 0.25),
                radius * 0.35,
                Color32::from_white_alpha(140),
            );
        } else {
            p.circle_filled(r.center(), radius * 0.85, LED_OFF_WELL);
        }
    }

    // 6b. Triangular Matrix LEDs (ORGAN MODEL, VIB/CHORUS, PIANO SELECT, MOD 1/2, AMP, REVERB)
    for (idx, t) in assets.layout.tris.iter().enumerate() {
        let on = tri_states[idx];
        let r = norm_rect(t.x, t.y, t.w, t.h, plate_rect);
        let pts = match t.dir.as_str() {
            "left" => vec![r.left_center(), r.right_top(), r.right_bottom()],
            "right" => vec![r.right_center(), r.left_top(), r.left_bottom()],
            "up" => vec![r.center_top(), r.left_bottom(), r.right_bottom()],
            _ => vec![r.center_bottom(), r.left_top(), r.right_top()],
        };
        let fill = if on { LED_ACCENT } else { LED_OFF_WELL };
        let stroke = if on {
            egui::Stroke::new(1.0_f32, LED_ACCENT.gamma_multiply(0.5))
        } else {
            egui::Stroke::NONE
        };
        p.add(egui::Shape::convex_polygon(pts, fill, stroke));
    }

    // 7. Live ARM-verified OLED Displays (reusing bay_program::oled & bay_synth::oled)
    if let Some(main_oled) = assets.layout.oleds.get("main") {
        let r = main_oled.in_rect(plate_rect);
        let (organ_model, _) = state.organ_model_of(state.organ_ui.focus_layer);
        let summary = super::bay_program::oled::Summary {
            organ: format!("{organ_model:?}"),
            piano: state
                .loaded_piano_name
                .clone()
                .unwrap_or_else(|| format!("{:?}", state.piano_cat)),
            synth: state
                .loaded_sample_name
                .clone()
                .unwrap_or_else(|| format!("{:?}", state.synth_waveform)),
            piano_size: None,
            organ_bars: matches!(organ_model, OrganModel::B3)
                .then(|| state.organ_drawbars_of(state.organ_ui.focus_layer)),
            layers_on: [
                state.organ_a_active,
                state.organ_b_active,
                state.piano_a_active,
                state.piano_b_active,
                state.synth_a_active,
                state.synth_b_active,
                state.synth_c_active,
            ],
        };
        let mut oled_text = super::bay_program::oled::compose(&state.program_ui, &summary);
        // A user preset (`U:01`) has no program location: its own id stands in its place.
        if super::bay_program::store::ProgLoc::parse(&state.prog_id).is_none() {
            let loc = state.program_ui.loc.label();
            oled_text.big = oled_text.big.replacen(&loc, &state.prog_id, 1);
        }
        super::bay_program::oled::paint(&p, r, &oled_text, false);
    }
    if let Some(synth_oled) = assets.layout.oleds.get("synth") {
        let r = synth_oled.in_rect(plate_rect);
        if state.program_ui.display1_blank() {
            // ARM-verified: display 1 blanks while a Program list / Import / Organize screen is open.
            p.rect_filled(r, 2.0, OLED_BG);
        } else {
            super::bay_synth::oled::paint_oled_in_rect(
                &p,
                r,
                &mut state.synth_ui,
                state.loaded_sample_name.as_deref(),
                None,
            );
        }
    }

    // 8. Interactive 88-Key Keybed (single hit-box so drag glissando & black-key priority work)
    let mut keys_bbox = Rect::NOTHING;
    for key in &assets.layout.keys {
        keys_bbox = keys_bbox.union(norm_rect(key.x, key.y, key.w, key.h, plate_rect));
    }
    if keys_bbox.is_positive() {
        let resp = ui
            .interact(
                keys_bbox,
                ui.id().with("stage4_baked_keybed"),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.is_pointer_button_down_on() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let hit = assets
                    .layout
                    .keys
                    .iter()
                    .find(|k| k.black && norm_rect(k.x, k.y, k.w, k.h, plate_rect).contains(pos))
                    .or_else(|| {
                        assets.layout.keys.iter().find(|k| {
                            !k.black && norm_rect(k.x, k.y, k.w, k.h, plate_rect).contains(pos)
                        })
                    });
                let new_note = hit.map(|k| k.midi);
                if state.mouse_held_note != new_note {
                    if let Some(old) = state.mouse_held_note.take() {
                        audio_handle.send_keyboard_midi(MidiEvent::NoteOff {
                            channel: 0,
                            note: old,
                            velocity: 0,
                        });
                    }
                    if let (Some(n), Some(k)) = (new_note, hit) {
                        state.mouse_held_note = Some(n);
                        let kr = norm_rect(k.x, k.y, k.w, k.h, plate_rect);
                        let vel = super::keybed_velocity::velocity_at(
                            pos.y - kr.top(),
                            k.black,
                            keys_bbox.height(),
                        );
                        audio_handle.send_keyboard_midi(MidiEvent::NoteOn {
                            channel: 0,
                            note: n,
                            velocity: vel,
                        });
                        for c in state.program_ui.key_pressed(n) {
                            audio_handle.send_command(c);
                        }
                    }
                }
            }
        } else if let Some(old) = state.mouse_held_note.take() {
            audio_handle.send_keyboard_midi(MidiEvent::NoteOff {
                channel: 0,
                note: old,
                velocity: 0,
            });
        }
    }
    // Render pressed keys matching HTML/CSS .key-white.active & .key-black.active verbatim:
    // - Clipped at `keys_bbox.top()` so keys never bleed over the felt lip, while allowing
    //   `shift_y` (2px) downward travel into the black bottom trim (CSS `transform: translateY(2px)`).
    // - White keys use the exact CSS 4-stop vertical gradient + 1px bottom lip + side recession shadows.
    // - Overlapping unpressed black keys restore their drop shadow and verbatim baked Fatar TP/40 pixels.
    // - Pressed black keys translate their verbatim baked pixels down 2px with CSS active inset shadows.
    if keys_bbox.is_positive() {
        let shift_y = (2.0 * scale_x).max(1.5);
        let key_clip = Rect::from_min_max(
            keys_bbox.min,
            pos2(keys_bbox.max.x, keys_bbox.max.y + shift_y),
        );
        let key_p = p.with_clip_rect(key_clip);
        let mut pressed_white_rects: Vec<Rect> = Vec::new();
        for key in &assets.layout.keys {
            if key.black {
                continue;
            }
            let is_pressed = state.midi_active_keys[key.midi as usize]
                || state.mouse_held_note == Some(key.midi)
                || state.computer_kb.is_sounding(key.midi);
            if is_pressed {
                let r = norm_rect(key.x, key.y, key.w, key.h, plate_rect);
                pressed_white_rects.push(r);
                // Recessed gap under the felt lip where the key dropped down
                key_p.rect_filled(
                    Rect::from_min_max(r.left_top(), pos2(r.right(), r.top() + shift_y + 1.0)),
                    0.0,
                    Color32::from_rgb(88, 122, 124),
                );
                let r_down = r.translate(vec2(0.0, shift_y));
                // Exact CSS `.key-white.active` vertical gradient:
                // linear-gradient(180deg, #a9d6d6 0%, #c5e8e5 20%, #d3efe9 88%, #acd3d1 100%)
                paint_vertical_gradient(
                    &key_p,
                    r_down,
                    &[
                        (0.00, Color32::from_rgb(0xa9, 0xd6, 0xd6)),
                        (0.20, Color32::from_rgb(0xc5, 0xe8, 0xe5)),
                        (0.88, Color32::from_rgb(0xd3, 0xef, 0xe9)),
                        (1.00, Color32::from_rgb(0xac, 0xd3, 0xd1)),
                    ],
                );
                // Top felt-lip cast shadow + left/right neighbor-wall recession shadows
                key_p.rect_filled(
                    Rect::from_min_size(r_down.left_top(), vec2(r_down.width(), 3.0 * scale_x)),
                    0.0,
                    Color32::from_black_alpha(38),
                );
                let side_w = (1.5 * scale_x).max(1.0);
                key_p.rect_filled(
                    Rect::from_min_size(r_down.left_top(), vec2(side_w, r_down.height())),
                    0.0,
                    Color32::from_black_alpha(28),
                );
                key_p.rect_filled(
                    Rect::from_min_max(
                        pos2(r_down.right() - side_w, r_down.top()),
                        r_down.right_bottom(),
                    ),
                    0.0,
                    Color32::from_black_alpha(28),
                );
                // CSS `border-right: 1px solid #9d957f` & `border-bottom: 1px solid #b8af97`
                key_p.line_segment(
                    [r_down.right_top(), r_down.right_bottom()],
                    egui::Stroke::new(1.0_f32, Color32::from_rgb(0x9d, 0x95, 0x7f)),
                );
                key_p.line_segment(
                    [
                        pos2(r_down.left(), r_down.bottom() - 0.5),
                        pos2(r_down.right(), r_down.bottom() - 0.5),
                    ],
                    egui::Stroke::new(1.0_f32, Color32::from_rgb(0x8f, 0xb4, 0xb2)),
                );
            }
        }
        let plate_down = plate_rect.translate(vec2(0.0, shift_y));
        for key in &assets.layout.keys {
            if !key.black {
                continue;
            }
            let is_pressed = state.midi_active_keys[key.midi as usize]
                || state.mouse_held_note == Some(key.midi)
                || state.computer_kb.is_sounding(key.midi);
            let r = norm_rect(key.x, key.y, key.w, key.h, plate_rect);
            let overlaps_pressed_white = pressed_white_rects.iter().any(|wr| wr.intersects(r));
            if is_pressed {
                // Darken the recessed top gap under the felt lip
                key_p.rect_filled(
                    Rect::from_min_max(r.left_top(), pos2(r.right(), r.top() + shift_y + 1.0)),
                    0.0,
                    Color32::from_rgb(7, 10, 16),
                );
                // Paint verbatim baked Fatar TP/40 black key shifted down by `shift_y`
                assets.paint_plate_region(&key_p, plate_down, key.x, key.y, key.w, key.h);
                let r_down = r.translate(vec2(0.0, shift_y));
                // CSS `.key-black.active`: inset top shadow + shorter pressed front skirt
                key_p.rect_filled(
                    Rect::from_min_size(r_down.left_top(), vec2(r_down.width(), 3.5 * scale_x)),
                    0.0,
                    Color32::from_black_alpha(150),
                );
                let skirt_h = (10.0 * scale_x).min(r_down.height() * 0.25);
                key_p.rect_filled(
                    Rect::from_min_max(
                        pos2(r_down.left() + 1.0, r_down.bottom() - skirt_h),
                        pos2(r_down.right() - 1.0, r_down.bottom() - 1.0),
                    ),
                    0.0,
                    Color32::from_rgba_unmultiplied(0x1b, 0x24, 0x36, 165),
                );
                key_p.line_segment(
                    [
                        pos2(r_down.left() + 2.0, r_down.bottom() - skirt_h),
                        pos2(r_down.right() - 2.0, r_down.bottom() - skirt_h),
                    ],
                    egui::Stroke::new(1.0_f32, Color32::from_white_alpha(26)),
                );
            } else if overlaps_pressed_white {
                // Restore CSS `.key-black` drop shadow over the pressed white key before painting the black key
                key_p.rect_filled(
                    r.translate(vec2(1.5 * scale_x, 2.0 * scale_x)),
                    2.5 * scale_x,
                    Color32::from_black_alpha(115),
                );
                key_p.rect_filled(
                    r.translate(vec2(-scale_x, scale_x)),
                    2.5 * scale_x,
                    Color32::from_black_alpha(75),
                );
                assets.paint_plate_region(&key_p, plate_rect, key.x, key.y, key.w, key.h);
            }
        }
    }
}

/// Paint a smooth vertical multi-stop linear gradient inside `rect` using a vertex-colored `egui::Mesh`.
fn paint_vertical_gradient(painter: &Painter, rect: Rect, stops: &[(f32, Color32)]) {
    if stops.len() < 2 || !rect.is_positive() {
        return;
    }
    let mut mesh = egui::Mesh::default();
    for pair in stops.windows(2) {
        let (t0, c0) = pair[0];
        let (t1, c1) = pair[1];
        let y0 = rect.top() + rect.height() * t0;
        let y1 = rect.top() + rect.height() * t1;
        let base = mesh.vertices.len() as u32;
        mesh.vertices.push(egui::epaint::Vertex {
            pos: pos2(rect.left(), y0),
            uv: egui::epaint::WHITE_UV,
            color: c0,
        });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: pos2(rect.right(), y0),
            uv: egui::epaint::WHITE_UV,
            color: c0,
        });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: pos2(rect.right(), y1),
            uv: egui::epaint::WHITE_UV,
            color: c1,
        });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: pos2(rect.left(), y1),
            uv: egui::epaint::WHITE_UV,
            color: c1,
        });
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    painter.add(egui::Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::AudioHandle;
    use std::collections::BTreeSet;

    #[test]
    fn baked_panel_renders_all_layers_without_panics() {
        let mut state = Stage4PanelState {
            mouse_held_note: Some(60), // pressed white key C4
            pitch_stick: 0.45,
            mod_wheel: 0.65,
            ..Default::default()
        };
        state.midi_active_keys[61] = true; // pressed black key C#4
        let (audio, _rx) = AudioHandle::new();
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                render_baked_panel(ui, &mut state, &audio);
            });
        });
    }

    #[test]
    fn baked_layout_contains_all_interactive_controls_ladders_and_tris() {
        let ctx = egui::Context::default();
        let assets = BakedPanelAssets::get_or_load(&ctx);
        let l = &assets.layout;
        assert!(
            l.knobs.len() >= 30,
            "expected >= 30 knobs, got {}",
            l.knobs.len()
        );
        assert!(
            l.buttons.len() >= 80,
            "expected >= 80 buttons, got {}",
            l.buttons.len()
        );
        assert_eq!(l.faders.len(), 7, "expected 7 layer faders");
        assert_eq!(l.fader_ladders.len(), 7, "expected 7 fader LED ladders");
        assert!(l.fader_ladders.iter().all(|segs| segs.len() == 11));
        assert_eq!(l.drawbars.len(), 9, "expected 9 organ drawbars");
        assert_eq!(l.drawbar_ladders.len(), 9, "expected 9 drawbar LED ladders");
        assert!(l.drawbar_ladders.iter().all(|segs| segs.len() == 8));
        assert_eq!(l.keys.len(), 88, "expected 88 keybed keys");
        assert!(l.oleds.contains_key("main") && l.oleds.contains_key("synth"));
        assert!(l.wheels.contains_key("pitch_stick") && l.wheels.contains_key("mod_wheel"));

        let tri_groups: BTreeSet<&str> = l.tris.iter().map(|t| t.group.as_str()).collect();
        assert_eq!(l.tris.len(), 42, "expected 42 triangular matrix LEDs");
        for expected in [
            "org-model",
            "org-vib",
            "pno-cat",
            "fx-mod1",
            "fx-mod2",
            "fx-amp",
            "fx-rev",
        ] {
            assert!(
                tri_groups.contains(expected),
                "missing triangular LED group {expected}"
            );
        }
    }

    #[test]
    fn every_baked_knob_dispatches_real_audio_or_program_change() {
        let ctx = egui::Context::default();
        let assets = BakedPanelAssets::get_or_load(&ctx);
        assert_eq!(assets.layout.knobs.len(), 31, "expected all 31 panel knobs");

        for k in &assets.layout.knobs {
            let mut state = Stage4PanelState::default();
            let (audio, rx) = AudioHandle::new();
            let before_loc = state.program_ui.browse;

            apply_baked_knob(k.index, 0.73, 0.25, false, &mut state, &audio);

            let cmds: Vec<_> = rx.try_iter().collect();
            let program_moved = state.program_ui.browse != before_loc;
            assert!(
                !cmds.is_empty() || program_moved,
                "knob {} (encoder={}) produced neither an AudioCommand nor a ProgramUi navigation",
                k.index,
                k.encoder
            );
            // Verify every dispatched AudioCommand applies cleanly to a live Stage4Engine.
            let mut engine = nord_core::engine::Stage4Engine::new(48_000.0);
            let mut master_vol = 0.85_f32;
            for cmd in cmds {
                crate::audio::apply_audio_command(cmd, &mut engine, &mut master_vol);
            }
            let mut l = [0.0_f32; 64];
            let mut r = [0.0_f32; 64];
            engine.process_block(&mut l, &mut r);
            assert!(
                l.iter().chain(r.iter()).all(|s| s.is_finite()),
                "knob {} produced non-finite DSP output",
                k.index
            );
        }
    }

    /// A press on the rim of a drawn knob must reach it: with smaller areas the press landed on
    /// the empty plate and nothing could be edited.
    #[test]
    fn active_areas_cover_what_is_drawn() {
        let l = BakedPanelAssets::get_or_load(&egui::Context::default()).layout;
        let mid = |p: &[i32; 4]| {
            vec2(
                p[0] as f32 + p[2] as f32 / 2.0,
                p[1] as f32 + p[3] as f32 / 2.0,
            )
        };
        for (i, a) in l.knobs.iter().enumerate() {
            assert!(KNOB_HIT >= a.px[2].max(a.px[3]) as f32 + 10.0, "knob {i}");
            for b in &l.knobs[i + 1..] {
                assert!(
                    (mid(&a.px) - mid(&b.px)).length() >= KNOB_HIT,
                    "{} {}",
                    a.index,
                    b.index
                );
            }
        }
    }

    #[test]
    fn aspect_is_the_layouts() {
        let l = BakedPanelAssets::get_or_load(&egui::Context::default()).layout;
        let px = &l.chassis_px;
        assert_eq!(aspect(), px.width as f32 / px.height as f32);
    }

    /// A knob must send real units and then show where it was put: an earlier version sent `0..1`
    /// as Hz and dB, which closed the filter as soon as FREQ moved.
    #[test]
    fn every_knob_shows_the_position_it_was_set_to() {
        for idx in (0..=30).filter(|i| !matches!(i, 2..=6)) {
            let mut state = Stage4PanelState::default();
            let (audio, _rx) = AudioHandle::new();
            let from = baked_sync::knob_value(idx, &state).expect("a pot");
            // Drags pass through the stored position, where a pot picks its value up.
            for val in [from, 0.75] {
                apply_baked_knob(idx, val, 0.0, false, &mut state, &audio);
            }
            let shown = baked_sync::knob_value(idx, &state).unwrap();
            let step = if idx == 8 { 0.09 } else { 0.06 }; // ARP RANGE and synced rates step
            assert!((shown - 0.75).abs() <= step, "knob {idx} shows {shown}");
        }
    }

    #[test]
    fn filter_and_eq_knobs_send_hz_and_db() {
        let mut s = Stage4PanelState::default();
        let (audio, _rx) = AudioHandle::new();
        for (idx, val) in [(15, 1.0), (22, 0.0), (23, 0.5), (25, 1.0), (26, 0.0)] {
            apply_baked_knob(idx, val, 0.0, false, &mut s, &audio);
        }
        assert!((s.synth_cutoff - 15_000.0).abs() < 1.0);
        let c = &s.fx_ui.chains[0];
        assert!((c.mid_freq - 200.0).abs() < 0.1);
        assert_eq!((c.bass, c.treble), (0.0, 15.0));
        assert!((c.tempo_ms - 20.0).abs() < 0.01);
    }

    #[test]
    fn a_released_pitch_stick_ends_with_a_centred_bend() {
        let mut stick = 1.0;
        let mut sent = Vec::new();
        while spring_back(&mut stick) {
            sent.push(bend_value(stick));
        }
        assert_eq!(sent.last(), Some(&8192));
        assert!(sent.len() > 1 && sent.windows(2).all(|w| w[1] < w[0]));
        assert_eq!((bend_value(-1.0), bend_value(1.0)), (0, 16383));
    }

    /// The front tip of a black key is `BLACK_H` of the keybed down, for the loudest note.
    #[test]
    fn black_keys_of_the_plate_are_as_long_as_the_velocity_curve_expects() {
        let l = BakedPanelAssets::get_or_load(&egui::Context::default()).layout;
        let top = l.keys.iter().map(|k| k.y).fold(f32::MAX, f32::min);
        let bottom = l.keys.iter().map(|k| k.y + k.h).fold(0.0, f32::max);
        for k in l.keys.iter().filter(|k| k.black) {
            let share = (k.y + k.h - top) / (bottom - top);
            assert!(
                (share - super::super::keybed_velocity::BLACK_H).abs() < 0.05,
                "{share}"
            );
        }
    }

    #[test]
    fn drawbars_follow_the_focused_layer_and_drawbar_live() {
        let mut s = Stage4PanelState::default();
        let a = s.organ_drawbars;
        s.organ_ui.focus_layer = 1;
        assert!(s.set_shown_drawbar(0, 5));
        assert!(!s.set_shown_drawbar(0, 5));
        assert_eq!((s.organ_drawbars, s.organ_ui.drawbars_b[0]), (a, 5));
        let edit = crate::audio::OrganEdit::Drawbars {
            layer: 1,
            bars: s.organ_ui.drawbars_b,
        };
        assert_eq!(s.drawbar_edits(), [edit]);
        s.organ_ui.drawbar_live = true;
        assert!(s.set_shown_drawbar(1, 3));
        assert_eq!(s.shown_drawbars()[1], 3);
        assert_eq!((s.organ_drawbars, s.organ_ui.drawbars_b[0]), (a, 5));
    }
}
