//! Collapsible Performance Footer: ergonomic Pitch/Mod/AT Wheels, 2D XY Pad,
//! split zone rail (`zone_rail`), and velocity-sensitive on-screen Keybed.

use super::keybed_geometry::{is_black_note, KeyGeometry, KeyView};
use super::keybed_scroll::{arrow, beyond, ARROW_W};
use super::state::{ExprMode, ModernUiState};
use super::theme::{self, accent_morph, accent_piano, accent_synth, dim_accent, text_muted};
use super::zone_rail::render_zone_rail;
use super::zones::Section;
use crate::audio::{AudioCommand, AudioHandle, SynthEdit};
use crate::modern_ui::components::segment;
use crate::panel::Stage4PanelState;
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use nord_core::midi::MidiEvent;

/// Keys are never shorter than this. ASSUMED: the height the keybed always had; layout choice.
const MIN_KEYBED_HEIGHT: f32 = 84.0;

/// Renders the collapsible performance footer (status bar + Expression module + Keybed).
pub fn render_footer(
    ui: &mut Ui,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
) {
    handle_pc_keyboard(ui.ctx(), state, modern, audio);
    // The bend range chips and readouts follow the focused Synth layer (manual p.28).
    let syn_layer = modern.kb.focus(Section::Synth);
    // Status / Collapse bar
    ui.horizontal(|ui| {
        // As high as the button at the right end, so the texts share its centre line.
        ui.set_min_height(22.0);
        let note_txt = match state.mouse_held_note {
            Some(n) => format!("Note MIDI {n}"),
            None => "Ready · Click keys or play MIDI".to_string(),
        };
        ui.label(
            egui::RichText::new(note_txt)
                .size(9.5)
                .monospace()
                .color(accent_piano()),
        );
        // The zones are on the rail above the keys. A plugin editor leaves the chords to its host.
        if modern.app_shortcuts {
            ui.label(
                egui::RichText::new("Ctrl+K Presets · Ctrl+S Save")
                    .size(9.0)
                    .color(text_muted()),
            );
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let lbl = if modern.keybed_collapsed {
                "SHOW KEYS"
            } else {
                "HIDE KEYS"
            };
            let (hk_rect, hk_resp) = ui.allocate_exact_size(Vec2::new(82.0, 22.0), Sense::click());
            let hk_resp = hk_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            {
                let p = ui.painter();
                let bg = if hk_resp.hovered() {
                    theme::bg_surface_3()
                } else {
                    theme::bg_surface_2()
                };
                p.rect(
                    hk_rect,
                    crate::modern_ui::theme::corner(5),
                    bg,
                    Stroke::new(1.0_f32, theme::border_subtle()),
                    egui::StrokeKind::Inside,
                );
                p.text(
                    Pos2::new(hk_rect.left() + 9.0, hk_rect.center().y),
                    Align2::LEFT_CENTER,
                    lbl,
                    FontId::proportional(9.5),
                    theme::text_secondary(),
                );
                let cx = hk_rect.right() - 10.0;
                let cy = hk_rect.center().y;
                let tri = if modern.keybed_collapsed {
                    vec![
                        Pos2::new(cx - 3.0, cy + 1.5),
                        Pos2::new(cx, cy - 2.0),
                        Pos2::new(cx + 3.0, cy + 1.5),
                    ]
                } else {
                    vec![
                        Pos2::new(cx - 3.0, cy - 1.5),
                        Pos2::new(cx, cy + 2.0),
                        Pos2::new(cx + 3.0, cy - 1.5),
                    ]
                };
                p.add(egui::Shape::convex_polygon(tri, text_muted(), Stroke::NONE));
            }
            if hk_resp.clicked() {
                modern.keybed_collapsed = !modern.keybed_collapsed;
            }
        });
    });

    if modern.keybed_collapsed {
        return;
    }

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        // Left: Ergonomic Expression Module (HTML-matched segmented [Wheels|XY Pad] & [±2|±7|±12])
        let module = egui::Frame::NONE
            .fill(theme::bg_surface())
            .stroke(Stroke::new(1.0_f32, theme::border_subtle()))
            .corner_radius(crate::modern_ui::theme::corner(6))
            .inner_margin(egui::Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(214.0);
                    ui.set_height(98.0);
                    ui.horizontal(|ui| {
                        // Segmented [ Wheels | XY Pad ] capsule
                        egui::Frame::NONE
                            .fill(theme::bg_inset())
                            .stroke(Stroke::new(1.0_f32, theme::border_subtle()))
                            .corner_radius(crate::modern_ui::theme::corner(6))
                            .inner_margin(egui::Margin::same(2))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    for (lbl, mode) in
                                        [("Wheels", ExprMode::Wheels), ("XY Pad", ExprMode::XyPad)]
                                    {
                                        let active = modern.expr_mode == mode;
                                        let fill = if active {
                                            theme::bg_surface_3()
                                        } else {
                                            Color32::TRANSPARENT
                                        };
                                        let txt = if active {
                                            theme::text_primary()
                                        } else {
                                            text_muted()
                                        };
                                        if segment(ui, 46.0, egui::Button::new(
                                                    egui::RichText::new(lbl)
                                                        .size(9.5)
                                                        .strong()
                                                        .color(txt),
                                                )
                                                .fill(fill)
                                                .stroke(Stroke::NONE)
                                                .corner_radius(crate::modern_ui::theme::corner(4)),
                                            )
                                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            modern.expr_mode = mode;
                                        }
                                    }
                                });
                            });
                        // Segmented [ ±2 | ±7 | ±12 ] capsule
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            egui::Frame::NONE
                                .fill(theme::bg_inset())
                                .stroke(Stroke::new(1.0_f32, theme::border_subtle()))
                                .corner_radius(crate::modern_ui::theme::corner(6))
                                .inner_margin(egui::Margin::same(2))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 2.0;
                                        for st in [2i8, 7, 12] {
                                            let active = state.synth_ui.pstick_range[syn_layer] == st;
                                            let fill = if active {
                                                theme::bg_surface_3()
                                            } else {
                                                Color32::TRANSPARENT
                                            };
                                            let txt = if active {
                                                theme::text_primary()
                                            } else {
                                                text_muted()
                                            };
                                            if segment(ui, 26.0, egui::Button::new(
                                                        egui::RichText::new(format!("±{st}"))
                                                            .size(9.0)
                                                            .strong()
                                                            .color(txt),
                                                    )
                                                    .fill(fill)
                                                    .stroke(Stroke::NONE)
                                                    .corner_radius(crate::modern_ui::theme::corner(4)),
                                                )
                                                .on_hover_text("Pitch Stick range of the Synth layers (PSTICK RNG, manual p.28); Organ and Piano bend 2 semitones")
                                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                .clicked()
                                            {
                                                set_pstick_range(state, audio, syn_layer, st);
                                            }
                                        }
                                    });
                                });
                        });
                    });
                    ui.add_space(4.0);
                    match modern.expr_mode {
                        ExprMode::Wheels => {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                render_pitch_wheel(ui, state, audio, syn_layer);
                                render_mod_wheel(ui, state, audio);
                                render_at_wheel(ui, modern, audio);
                            });
                        }
                        ExprMode::XyPad => {
                            render_xy_pad(ui, state, audio, syn_layer);
                        }
                    }
                });
            });
        let module_bottom = module.response.rect.bottom();

        // Right: Split zone rail + Interactive Keybed (A0..C8, or what fits) between its arrows
        ui.vertical(|ui| render_keys(ui, state, modern, audio, module_bottom));
    });
}

/// Gap between an arrow and the keys.
const ARROW_GAP: f32 = 2.0;

/// The zone rail and, below it, the keybed between its two octave arrows.
fn render_keys(
    ui: &mut Ui,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    module_bottom: f32,
) {
    let inset = ARROW_W + ARROW_GAP;
    let w = (ui.available_width() - 2.0 * inset).max(200.0);
    let view = KeyView::fit(w, modern.keybed_shift);
    ui.spacing_mut().item_spacing.x = ARROW_GAP;
    ui.horizontal(|ui| {
        ui.add_space(inset);
        render_zone_rail(ui, state, modern, w, view);
    });
    ui.add_space(3.0);
    // The keys end where the expression module does.
    let height = (module_bottom - ui.cursor().top()).max(MIN_KEYBED_HEIGHT);
    ui.horizontal(|ui| {
        side_arrow(ui, state, modern, view, -1, height);
        render_keybed(ui, state, audio, w, height, view);
        side_arrow(ui, state, modern, view, 1, height);
    });
}

/// The octave arrow of one end: it moves the view and marks a note sounding beyond it.
fn side_arrow(
    ui: &mut Ui,
    state: &Stage4PanelState,
    modern: &mut ModernUiState,
    view: KeyView,
    step: i8,
    height: f32,
) {
    let sounding =
        |n: u8| state.midi_active_keys[usize::from(n)] || state.computer_kb.is_sounding(n);
    let off = beyond(sounding, view.low(), view.high(), step);
    if arrow(ui, step, height, view.can_move(step), off).clicked() && view.can_move(step) {
        modern.keybed_shift = view.stepped(step);
    }
}

/// Drives computer-keyboard playing via the shared `panel::computer_kb::drive` engine
/// (handles physical keys, ignores OS key-repeat, Spacebar sustain pedal, Z/X octave shift,
/// and releases held notes on focus loss or overlay open).
fn handle_pc_keyboard(
    ctx: &egui::Context,
    state: &mut Stage4PanelState,
    modern: &ModernUiState,
    audio: &AudioHandle,
) {
    if modern.browser_open
        || modern.save_modal_open
        || modern.settings_open
        || modern.setup_wizard_open
    {
        let mut out = Vec::new();
        state.computer_kb.release_all(&mut out);
        for ev in out {
            audio.send_keyboard_midi(ev);
        }
        return;
    }
    crate::panel::computer_kb::drive(ctx, state, audio);
}

/// A bend range chip: PSTICK RNG of the focused Synth layer `layer` (manual p.28), kept in the
/// panel state so the readouts and the chip highlight follow it.
fn set_pstick_range(state: &mut Stage4PanelState, audio: &AudioHandle, layer: usize, st: i8) {
    let layer = layer.min(2);
    state.synth_ui.pstick_range[layer] = st;
    audio.send_command(AudioCommand::Synth(SynthEdit::PstickRange {
        layer: layer as u8,
        semitones: st,
    }));
}

pub(super) fn send_pitch_bend(audio: &AudioHandle, norm_bipolar: f32) {
    let val = ((norm_bipolar.clamp(-1.0, 1.0) + 1.0) * 8191.5).round() as u16;
    audio.send_keyboard_midi(MidiEvent::PitchBend {
        channel: 0,
        value: val,
    });
}

fn send_mod_wheel(audio: &AudioHandle, norm: f32) {
    let val = (norm.clamp(0.0, 1.0) * 127.0).round() as u8;
    audio.send_keyboard_midi(MidiEvent::ControlChange {
        channel: 0,
        controller: nord_core::midi::cc::MOD_WHEEL,
        value: val,
    });
}

/// Draws subtle horizontal ribbed wheel lines inside Pitch / Mod / Aftertouch wells.
fn paint_wheel_ribs(p: &egui::Painter, rect: Rect) {
    let rib_col = if theme::is_light_mode() {
        Color32::from_black_alpha(20)
    } else {
        Color32::from_white_alpha(20)
    };
    let lines = 7;
    for i in 1..=lines {
        let y = rect.top() + (rect.height() * (i as f32) / ((lines + 1) as f32));
        p.line_segment(
            [
                Pos2::new(rect.left() + 6.0, y),
                Pos2::new(rect.right() - 6.0, y),
            ],
            Stroke::new(1.0_f32, rib_col),
        );
    }
}

/// The bend range of the XY pad: `-12` / `-24` reach only 2 semitones up under the firmware law
/// and bend the other way without it.
fn pitch_range_label(range: i8, law: bool) -> String {
    let n = range.unsigned_abs();
    match (range < 0, law) {
        (false, _) => format!("PITCH +-{n}st"),
        (true, true) => format!("PITCH +{}/-{n}st", nord_core::engine::PSTICK_DEFAULT_RANGE),
        (true, false) => format!("PITCH -+{n}st"),
    }
}

/// The stick readout in semitones of the focused Synth layer, as the engine bends it.
fn pitch_readout(stick: f32, range: i8, law: bool) -> String {
    let semitones = if law {
        nord_core::engine::synth_bend_semitones(stick, range)
    } else {
        stick * f32::from(range)
    };
    // `+ 0.0` turns a negative zero into `+0.0`
    format!("P {:+.1}", semitones + 0.0)
}

fn render_pitch_wheel(
    ui: &mut Ui,
    state: &mut Stage4PanelState,
    audio: &AudioHandle,
    syn_layer: usize,
) {
    ui.allocate_ui_with_layout(
        Vec2::new(62.0, 72.0),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            let (rect, resp) =
                ui.allocate_exact_size(Vec2::new(56.0, 52.0), Sense::click_and_drag());
            let resp = resp.on_hover_cursor(egui::CursorIcon::ResizeVertical);
            if resp.dragged() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let norm =
                        (1.0 - (pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
                    state.pitch_stick = (norm - 0.5) * 2.0;
                    send_pitch_bend(audio, state.pitch_stick);
                }
            } else if resp.drag_stopped() {
                state.pitch_stick = 0.0;
                send_pitch_bend(audio, 0.0);
            }
            let p = ui.painter();
            p.rect(
                rect,
                crate::modern_ui::theme::corner(5),
                theme::bg_inset(),
                Stroke::new(1.0_f32, theme::border_strong()),
                egui::StrokeKind::Inside,
            );
            paint_wheel_ribs(p, rect);
            p.line_segment(
                [
                    Pos2::new(rect.left(), rect.center().y),
                    Pos2::new(rect.right(), rect.center().y),
                ],
                Stroke::new(1.0_f32, theme::border_strong()),
            );
            let y = rect.center().y - state.pitch_stick * (rect.height() * 0.40);
            let fill = Rect::from_min_max(
                Pos2::new(rect.left() + 3.0, y.min(rect.center().y)),
                Pos2::new(rect.right() - 3.0, y.max(rect.center().y)),
            );
            p.rect_filled(
                fill,
                crate::modern_ui::theme::corner(2),
                dim_accent(accent_piano(), 120),
            );
            let thumb = Rect::from_center_size(
                Pos2::new(rect.center().x, y),
                Vec2::new(rect.width() - 6.0, 10.0),
            );
            p.rect_filled(
                thumb,
                crate::modern_ui::theme::corner(3),
                theme::text_primary(),
            );
            ui.label(
                egui::RichText::new(pitch_readout(
                    state.pitch_stick,
                    state.synth_ui.pstick_range[syn_layer.min(2)],
                    state.synth_pstick_law,
                ))
                .size(8.5)
                .monospace()
                .color(theme::text_secondary()),
            );
        },
    );
}

fn render_mod_wheel(ui: &mut Ui, state: &mut Stage4PanelState, audio: &AudioHandle) {
    ui.allocate_ui_with_layout(
        Vec2::new(62.0, 72.0),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            let (rect, resp) =
                ui.allocate_exact_size(Vec2::new(56.0, 52.0), Sense::click_and_drag());
            let resp = resp.on_hover_cursor(egui::CursorIcon::ResizeVertical);
            if resp.clicked() || resp.dragged() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    state.mod_wheel =
                        (1.0 - (pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
                    send_mod_wheel(audio, state.mod_wheel);
                }
            }
            let p = ui.painter();
            p.rect(
                rect,
                crate::modern_ui::theme::corner(5),
                theme::bg_inset(),
                Stroke::new(1.0_f32, theme::border_strong()),
                egui::StrokeKind::Inside,
            );
            paint_wheel_ribs(p, rect);
            let fill_h = state.mod_wheel * (rect.height() - 4.0);
            let fill = Rect::from_min_max(
                Pos2::new(rect.left() + 3.0, rect.bottom() - 2.0 - fill_h),
                Pos2::new(rect.right() - 3.0, rect.bottom() - 2.0),
            );
            p.rect_filled(
                fill,
                crate::modern_ui::theme::corner(2),
                dim_accent(accent_morph(), 125),
            );
            let y = rect.bottom() - 6.0 - state.mod_wheel * (rect.height() - 12.0);
            let thumb = Rect::from_center_size(
                Pos2::new(rect.center().x, y),
                Vec2::new(rect.width() - 6.0, 10.0),
            );
            p.rect_filled(
                thumb,
                crate::modern_ui::theme::corner(3),
                theme::text_primary(),
            );
            ui.label(
                egui::RichText::new(format!("M {}%", (state.mod_wheel * 100.0).round() as u32))
                    .size(8.5)
                    .monospace()
                    .color(theme::text_secondary()),
            );
        },
    );
}

fn render_at_wheel(ui: &mut Ui, modern: &mut ModernUiState, audio: &AudioHandle) {
    ui.allocate_ui_with_layout(
        Vec2::new(62.0, 72.0),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            let (rect, resp) =
                ui.allocate_exact_size(Vec2::new(56.0, 52.0), Sense::click_and_drag());
            let resp = resp.on_hover_cursor(egui::CursorIcon::ResizeVertical);
            if resp.dragged() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    modern.aftertouch =
                        (1.0 - (pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
                    audio.send_keyboard_midi(MidiEvent::ChannelAftertouch {
                        channel: 0,
                        pressure: (modern.aftertouch * 127.0).round() as u8,
                    });
                }
            } else if resp.drag_stopped() {
                modern.aftertouch = 0.0;
                audio.send_keyboard_midi(MidiEvent::ChannelAftertouch {
                    channel: 0,
                    pressure: 0,
                });
            }
            let p = ui.painter();
            p.rect(
                rect,
                crate::modern_ui::theme::corner(5),
                theme::bg_inset(),
                Stroke::new(1.0_f32, theme::border_strong()),
                egui::StrokeKind::Inside,
            );
            paint_wheel_ribs(p, rect);
            let fill_h = modern.aftertouch * (rect.height() - 4.0);
            let fill = Rect::from_min_max(
                Pos2::new(rect.left() + 3.0, rect.bottom() - 2.0 - fill_h),
                Pos2::new(rect.right() - 3.0, rect.bottom() - 2.0),
            );
            p.rect_filled(
                fill,
                crate::modern_ui::theme::corner(2),
                dim_accent(accent_synth(), 125),
            );
            let y = rect.bottom() - 6.0 - modern.aftertouch * (rect.height() - 12.0);
            let thumb = Rect::from_center_size(
                Pos2::new(rect.center().x, y),
                Vec2::new(rect.width() - 6.0, 10.0),
            );
            p.rect_filled(
                thumb,
                crate::modern_ui::theme::corner(3),
                theme::text_primary(),
            );
            ui.label(
                egui::RichText::new(format!(
                    "AT {}%",
                    (modern.aftertouch * 100.0).round() as u32
                ))
                .size(8.5)
                .monospace()
                .color(theme::text_secondary()),
            );
        },
    );
}

fn render_xy_pad(ui: &mut Ui, state: &mut Stage4PanelState, audio: &AudioHandle, syn_layer: usize) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(192.0, 74.0), Sense::click_and_drag());
    // only the primary button bends: the spring-back below answers that button's release
    let held = resp.is_pointer_button_down_on()
        && ui.input(|i| i.pointer.button_down(egui::PointerButton::Primary));
    if held || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let nx = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
            let ny = (1.0 - (pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
            state.pitch_stick = (nx - 0.5) * 2.0;
            state.mod_wheel = ny;
            send_pitch_bend(audio, state.pitch_stick);
            send_mod_wheel(audio, state.mod_wheel);
        }
    }
    // the pitch stick springs back after a click as after a drag
    if resp.drag_stopped() || resp.clicked() {
        state.pitch_stick = 0.0;
        send_pitch_bend(audio, 0.0);
    }
    let p = ui.painter();
    p.rect(
        rect,
        crate::modern_ui::theme::corner(5),
        theme::bg_inset(),
        Stroke::new(1.0_f32, theme::border_strong()),
        egui::StrokeKind::Inside,
    );
    p.line_segment(
        [
            Pos2::new(rect.center().x, rect.top()),
            Pos2::new(rect.center().x, rect.bottom()),
        ],
        Stroke::new(1.0_f32, theme::border_subtle()),
    );
    p.line_segment(
        [
            Pos2::new(rect.left(), rect.center().y),
            Pos2::new(rect.right(), rect.center().y),
        ],
        Stroke::new(1.0_f32, theme::border_subtle()),
    );
    let px = rect.center().x + state.pitch_stick * (rect.width() * 0.44);
    let py = rect.bottom() - 6.0 - state.mod_wheel * (rect.height() - 12.0);
    p.circle(
        Pos2::new(px, py),
        6.5,
        accent_morph(),
        Stroke::new(1.5_f32, theme::text_primary()),
    );
    p.text(
        rect.left_top() + Vec2::new(5.0, 3.0),
        Align2::LEFT_TOP,
        format!("MOD {}%", (state.mod_wheel * 100.0).round() as u32),
        FontId::monospace(8.0),
        text_muted(),
    );
    p.text(
        rect.right_bottom() + Vec2::new(-5.0, -3.0),
        Align2::RIGHT_BOTTOM,
        pitch_range_label(
            state.synth_ui.pstick_range[syn_layer.min(2)],
            state.synth_pstick_law,
        ),
        FontId::monospace(8.0),
        text_muted(),
    );
}

fn render_keybed(
    ui: &mut Ui,
    state: &mut Stage4PanelState,
    audio: &AudioHandle,
    width: f32,
    height: f32,
    view: KeyView,
) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click_and_drag());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let geo = KeyGeometry::new(rect.left(), rect.width(), view);
    let (low, high) = (view.low(), view.high());
    let white_w = geo.white_w();
    let black_w = geo.black_w();
    let black_h = rect.height() * 0.60;

    let hit_note = |pos: Pos2| -> Option<(u8, u8)> {
        let rx = pos.x - rect.left();
        let ry = pos.y - rect.top();
        if rx < 0.0 || ry < 0.0 || rx > rect.width() || ry > rect.height() {
            return None;
        }
        for m in (low..=high).filter(|&m| is_black_note(m)) {
            let kx = geo.key_left(m);
            if pos.x >= kx && pos.x <= kx + black_w && ry <= black_h {
                let vel = (20.0 + (ry / black_h).clamp(0.0, 1.0) * 107.0).round() as u8;
                return Some((m, vel));
            }
        }
        let idx = (rx / white_w).floor() as usize;
        let note = (low..=high).filter(|&m| !is_black_note(m)).nth(idx)?;
        let vel = (20.0 + (ry / rect.height()).clamp(0.0, 1.0) * 107.0).round() as u8;
        Some((note, vel))
    };

    if resp.is_pointer_button_down_on() || resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            if let Some((note, vel)) = hit_note(pos) {
                if state.mouse_held_note != Some(note) {
                    if let Some(old) = state.mouse_held_note.take() {
                        audio.send_keyboard_midi(MidiEvent::NoteOff {
                            channel: 0,
                            note: old,
                            velocity: 0,
                        });
                    }
                    audio.send_keyboard_midi(MidiEvent::NoteOn {
                        channel: 0,
                        note,
                        velocity: vel,
                    });
                    state.mouse_held_note = Some(note);
                }
            }
        }
    } else if let Some(old) = state.mouse_held_note.take() {
        audio.send_keyboard_midi(MidiEvent::NoteOff {
            channel: 0,
            note: old,
            velocity: 0,
        });
    }

    let p = ui.painter();
    let tray_bg = if theme::studio_light() {
        Color32::from_rgb(148, 163, 184)
    } else {
        theme::colors().tray
    };
    p.rect_filled(rect, crate::modern_ui::theme::corner(5), tray_bg);

    // Helper for smooth vertical gradient quad inside a rect
    let paint_vgrad = |r: Rect, top_c: Color32, bot_c: Color32| {
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(r.left_top(), top_c);
        mesh.colored_vertex(r.right_top(), top_c);
        mesh.colored_vertex(r.right_bottom(), bot_c);
        mesh.colored_vertex(r.left_bottom(), bot_c);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        p.add(egui::Shape::mesh(mesh));
    };

    // White keys (3D ivory bevel, soft top shadow, tactile front lip, luminous pressed state)
    let key_top = rect.top() + 3.0;
    for m in low..=high {
        if !is_black_note(m) {
            let x = geo.key_left(m);
            let kr = Rect::from_min_max(
                Pos2::new(x + 0.6, key_top),
                Pos2::new(x + white_w - 0.6, rect.bottom() - 1.5),
            );
            let active = state.mouse_held_note == Some(m)
                || state.midi_active_keys[usize::from(m)]
                || state.computer_kb.is_sounding(m);
            let cr = crate::modern_ui::theme::corners([0, 0, 4, 4]);
            if active {
                // Pressed key: recessed luminous sky-blue gradient + inner shadow
                p.rect_filled(kr, cr, Color32::from_rgb(14, 165, 233));
                paint_vgrad(
                    Rect::from_min_max(kr.min, Pos2::new(kr.right(), kr.bottom() - 3.0)),
                    Color32::from_rgb(56, 189, 248),
                    Color32::from_rgb(2, 132, 199),
                );
                paint_vgrad(
                    Rect::from_min_max(kr.min, Pos2::new(kr.right(), kr.top() + 8.0)),
                    Color32::from_black_alpha(55),
                    Color32::from_black_alpha(0),
                );
            } else {
                // Unpressed ivory key: bottom 3D thickness lip + smooth ivory face + top bevel shadow
                p.rect_filled(kr, cr, Color32::from_rgb(196, 205, 218));
                let face = Rect::from_min_max(kr.min, Pos2::new(kr.right(), kr.bottom() - 3.5));
                p.rect_filled(
                    face,
                    crate::modern_ui::theme::corners([0, 0, 3, 3]),
                    Color32::from_rgb(246, 249, 253),
                );
                paint_vgrad(
                    Rect::from_min_max(face.min, Pos2::new(face.right(), face.bottom() - 2.0)),
                    Color32::from_rgb(236, 241, 248),
                    Color32::from_rgb(252, 253, 255),
                );
                // Crisp subtle white specular line above the front lip
                p.line_segment(
                    [
                        Pos2::new(kr.left() + 1.5, face.bottom() - 0.5),
                        Pos2::new(kr.right() - 1.5, face.bottom() - 0.5),
                    ],
                    Stroke::new(1.0_f32, Color32::from_white_alpha(200)),
                );
                // Soft ambient shadow cast from top rail
                paint_vgrad(
                    Rect::from_min_max(kr.min, Pos2::new(kr.right(), kr.top() + 7.0)),
                    Color32::from_black_alpha(38),
                    Color32::from_black_alpha(0),
                );
            }
            if m % 12 == 0 {
                let oct = (m / 12) as i32 - 1;
                p.text(
                    Pos2::new(kr.center().x, kr.bottom() - 10.0),
                    Align2::CENTER_CENTER,
                    format!("C{oct}"),
                    FontId::monospace(8.0),
                    if active {
                        Color32::from_rgb(240, 249, 255)
                    } else {
                        Color32::from_rgb(100, 116, 139)
                    },
                );
            }
        }
    }

    // Classic Nord Stage crimson velvet felt strip along the top edge behind the keys
    p.rect_filled(
        Rect::from_min_max(
            Pos2::new(rect.left() + 1.0, rect.top() + 1.0),
            Pos2::new(rect.right() - 1.0, key_top + 0.5),
        ),
        crate::modern_ui::theme::corners([4, 4, 0, 0]),
        theme::colors().felt,
    );

    // Black keys on top (realistic ebony casing, drop shadow, raised glossy top face & sloped front bevel)
    for m in low..=high {
        if is_black_note(m) {
            let kx = geo.key_left(m);
            let kr = Rect::from_min_max(
                Pos2::new(kx, key_top),
                Pos2::new(kx + black_w, rect.top() + black_h),
            );
            let active = state.mouse_held_note == Some(m)
                || state.midi_active_keys[usize::from(m)]
                || state.computer_kb.is_sounding(m);
            let cr = crate::modern_ui::theme::corners([0, 0, 3, 3]);
            // Soft realistic drop shadow cast onto white keys
            let sh_off = if active {
                Vec2::new(1.0, 1.5)
            } else {
                Vec2::new(2.0, 3.2)
            };
            p.rect_filled(kr.translate(sh_off), cr, Color32::from_black_alpha(68));

            if active {
                // Pressed ebony key: luminous violet/sky bevel
                p.rect(
                    kr,
                    cr,
                    Color32::from_rgb(88, 28, 135),
                    Stroke::new(1.0_f32, Color32::from_rgb(59, 7, 100)),
                    egui::StrokeKind::Inside,
                );
                let top_face = Rect::from_min_max(
                    Pos2::new(kr.left() + 2.0, kr.top() + 1.0),
                    Pos2::new(kr.right() - 2.0, kr.bottom() - 4.5),
                );
                paint_vgrad(
                    top_face,
                    Color32::from_rgb(192, 132, 252),
                    Color32::from_rgb(126, 34, 206),
                );
                p.line_segment(
                    [
                        Pos2::new(top_face.left(), top_face.bottom()),
                        Pos2::new(top_face.right(), top_face.bottom()),
                    ],
                    Stroke::new(1.0_f32, Color32::from_rgb(233, 213, 255)),
                );
            } else {
                // Unpressed ebony key: dark obsidian casing + raised satin top face + specular front bevel
                p.rect(
                    kr,
                    cr,
                    Color32::from_rgb(10, 13, 20),
                    Stroke::new(1.0_f32, Color32::from_rgb(4, 6, 10)),
                    egui::StrokeKind::Inside,
                );
                let top_face = Rect::from_min_max(
                    Pos2::new(kr.left() + 2.2, kr.top() + 1.0),
                    Pos2::new(kr.right() - 2.2, kr.bottom() - 6.5),
                );
                paint_vgrad(
                    top_face,
                    Color32::from_rgb(48, 56, 74),
                    Color32::from_rgb(18, 23, 34),
                );
                // Crisp specular front bevel highlight
                p.line_segment(
                    [
                        Pos2::new(top_face.left() + 0.5, top_face.bottom()),
                        Pos2::new(top_face.right() - 0.5, top_face.bottom()),
                    ],
                    Stroke::new(1.1_f32, Color32::from_rgb(82, 95, 122)),
                );
                // Subtle side highlights on the raised ebony cap
                p.line_segment(
                    [top_face.left_top(), top_face.left_bottom()],
                    Stroke::new(0.8_f32, Color32::from_white_alpha(24)),
                );
            }
        }
    }

    // Crisp outer tray frame
    p.rect_stroke(
        rect,
        crate::modern_ui::theme::corner(5),
        Stroke::new(1.0_f32, theme::border_subtle()),
        egui::StrokeKind::Inside,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pitch_range_label_says_what_each_side_reaches() {
        assert_eq!(pitch_range_label(7, true), "PITCH +-7st");
        assert_eq!(pitch_range_label(-12, true), "PITCH +2/-12st");
        assert_eq!(pitch_range_label(-24, false), "PITCH -+24st");
    }

    #[test]
    fn the_pitch_readout_follows_the_bend_law() {
        assert_eq!(pitch_readout(0.0, -12, true), "P +0.0");
        assert_eq!(pitch_readout(0.0, -12, false), "P +0.0");
        assert_eq!(pitch_readout(1.0, -12, true), "P +2.0");
        assert_eq!(pitch_readout(-1.0, -12, true), "P -12.0");
        assert_eq!(pitch_readout(0.5, 12, true), "P +3.5");
        assert_eq!(pitch_readout(0.5, 12, false), "P +6.0");
    }

    #[test]
    fn a_bend_range_chip_sets_the_synth_pitch_stick_range() {
        let (audio, rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        set_pstick_range(&mut state, &audio, 1, 7);
        assert_eq!(
            state.synth_ui.pstick_range,
            [2, 7, 2],
            "only layer B changes"
        );
        assert!(matches!(
            rx.try_recv(),
            Ok(AudioCommand::Synth(SynthEdit::PstickRange {
                layer: 1,
                semitones: 7
            }))
        ));
    }

    #[test]
    fn the_status_line_claims_no_zones_and_offers_only_working_shortcuts() {
        for app_shortcuts in [true, false] {
            let ctx = egui::Context::default();
            let (audio, _rx) = AudioHandle::new();
            let mut state = Stage4PanelState::default();
            let mut modern = ModernUiState::new(true);
            modern.app_shortcuts = app_shortcuts;
            let out = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    render_footer(ui, &mut state, &mut modern, &audio);
                });
            });
            let painted = |part: &str| {
                out.shapes.iter().any(
                    |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text().contains(part)),
                )
            };
            assert!(!painted("Zones: 4"));
            assert_eq!(painted("Ctrl+K"), app_shortcuts);
        }
    }

    #[test]
    fn footer_renders_in_both_wheels_and_xy_modes() {
        let ctx = egui::Context::default();
        let (audio, _rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        for mode in [ExprMode::Wheels, ExprMode::XyPad] {
            modern.expr_mode = mode;
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    render_footer(ui, &mut state, &mut modern, &audio);
                });
            });
        }
    }

    #[test]
    fn a_right_or_middle_press_leaves_the_xy_pad_pitch_centred() {
        for button in [egui::PointerButton::Secondary, egui::PointerButton::Middle] {
            let ctx = egui::Context::default();
            let (audio, _rx) = AudioHandle::new();
            let mut state = Stage4PanelState::default();
            let mut at = Pos2::ZERO;
            let mut frame = |events: Vec<egui::Event>, state: &mut Stage4PanelState| {
                let raw = egui::RawInput {
                    events,
                    ..Default::default()
                };
                let _ = ctx.run(raw, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let start = ui.cursor().min;
                        at = start + Vec2::new(170.0, 37.0);
                        render_xy_pad(ui, state, &audio, 0);
                    });
                });
                at
            };
            let pos = frame(vec![], &mut state);
            let press = |pressed| egui::Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Default::default(),
            };
            frame(vec![egui::Event::PointerMoved(pos)], &mut state);
            frame(vec![press(true)], &mut state);
            frame(vec![press(false)], &mut state);
            frame(vec![], &mut state);
            assert_eq!(state.pitch_stick, 0.0, "{button:?}");
        }
    }

    /// Runs the footer at `width` points; `click` is a position to press and release the mouse at.
    fn played(
        state: &mut Stage4PanelState,
        modern: &mut ModernUiState,
        width: f32,
        click: Option<Pos2>,
    ) -> (egui::FullOutput, Vec<MidiEvent>) {
        let ctx = egui::Context::default();
        let (audio, rx) = AudioHandle::new();
        let mut frame = |events: Vec<egui::Event>| {
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 200.0))),
                events,
                ..Default::default()
            };
            ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    render_footer(ui, state, modern, &audio);
                });
            })
        };
        let mut out = frame(vec![]);
        if let Some(pos) = click {
            let press = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            frame(vec![egui::Event::PointerMoved(pos)]);
            frame(vec![press(true)]);
            frame(vec![press(false)]);
            out = frame(vec![]);
        }
        let midi = rx
            .try_iter()
            .filter_map(|c| match c {
                AudioCommand::Midi(e) | AudioCommand::Keyboard(e) => Some(e),
                _ => None,
            })
            .collect();
        (out, midi)
    }

    fn text_at(out: &egui::FullOutput, text: &str) -> Option<Pos2> {
        out.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == text => {
                Some(t.galley.rect.translate(t.pos.to_vec2()).center())
            }
            _ => None,
        })
    }

    #[test]
    fn a_wide_window_shows_c1_to_c8_and_a_narrow_one_fewer_keys() {
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let (wide, _) = played(&mut state, &mut modern, 1512.0, None);
        assert!(text_at(&wide, "C1").is_some() && text_at(&wide, "C8").is_some());
        let (narrow, _) = played(&mut state, &mut modern, 720.0, None);
        assert!(text_at(&narrow, "C4").is_some() && text_at(&narrow, "C8").is_none());
    }

    #[test]
    fn an_arrow_moves_the_view_by_an_octave() {
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let (out, _) = played(&mut state, &mut modern, 720.0, None);
        let up = text_at(&out, "›").expect("up arrow");
        played(&mut state, &mut modern, 720.0, Some(up));
        assert_eq!(modern.keybed_shift, 1);
    }

    #[test]
    fn a_note_beyond_the_view_is_named_on_its_arrow() {
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let (quiet, _) = played(&mut state, &mut modern, 1512.0, None);
        assert!(text_at(&quiet, "C0").is_none());
        state.midi_active_keys[12] = true;
        let (out, _) = played(&mut state, &mut modern, 1512.0, None);
        let name = text_at(&out, "C0").expect("C0 is named");
        let arrow = text_at(&out, "‹").expect("down arrow");
        assert!((name.x - arrow.x).abs() < 1.0, "{name:?} {arrow:?}");
    }

    #[test]
    fn the_lowest_key_on_screen_plays_a0() {
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let (out, _) = played(&mut state, &mut modern, 1512.0, None);
        let arrow = text_at(&out, "‹").expect("down arrow");
        let c1 = text_at(&out, "C1").expect("C1");
        // just right of the arrow, low on the key: the first white key
        let pos = Pos2::new(arrow.x + ARROW_W * 0.5 + ARROW_GAP + 4.0, c1.y);
        let (_, midi) = played(&mut state, &mut modern, 1512.0, Some(pos));
        assert!(
            midi.iter()
                .any(|e| matches!(e, MidiEvent::NoteOn { note: 21, .. })),
            "{midi:?}"
        );
    }

    /// Window widths in points: a larger text size narrows them (1512 / 1.4 = 1080).
    #[test]
    fn narrower_windows_show_fewer_keys() {
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let mut shown = |width: f32| {
            let (out, _) = played(&mut state, &mut modern, width, None);
            (1..=8)
                .filter(|o| text_at(&out, &format!("C{o}")).is_some())
                .count()
        };
        let counts = [1920.0, 1512.0, 1280.0, 1080.0, 900.0, 720.0, 514.0].map(&mut shown);
        assert_eq!(counts[..3], [8, 8, 8], "88 keys, C1..C8: {counts:?}");
        assert!(counts.windows(2).all(|w| w[1] <= w[0]), "{counts:?}");
        assert!(counts[4] < 8 && counts[6] >= 1, "{counts:?}");
    }
}
