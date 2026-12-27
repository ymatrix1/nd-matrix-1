//! Rotary arc knob. Vertical drag edits, double click resets.

mod format;

use super::name_slider;
use super::{tag, Shown};
use crate::modern_ui::theme::{self, tokens};
use crate::modern_ui::theme::{dim_accent, ACCENT_MORPH, TEXT_MUTED};
use egui::{Color32, Pos2, Sense, Stroke, Ui, Vec2};
use format::format_knob_value;

/// Arc knob with label and value under it (both absent for an empty label).
#[derive(Debug, Clone, Copy)]
pub struct Knob<'a> {
    pub label: &'a str,
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub unit: &'a str,
    /// Readout in place of the formatted value, for knobs whose position is a step of a table.
    pub shown: Option<&'a str>,
    pub accent: Color32,
    pub diameter: f32,
    pub morph_highlight: bool,
    /// Stable control id (nord-panel inventory id), recorded by [`tag`].
    pub id: Option<&'static str>,
}

impl Knob<'_> {
    pub fn show(self, ui: &mut Ui) -> Shown<f32> {
        let Knob {
            label,
            value,
            min,
            max,
            default,
            unit,
            shown,
            accent,
            diameter,
            morph_highlight,
            id,
        } = self;
        let text = |v: f32| match shown {
            Some(s) => s.to_string(),
            None => format_knob_value(v, min, max, unit),
        };
        let mut current = value;
        let value = &mut current;
        let mut changed = false;
        let mut response = None;
        let box_w = if label.is_empty() {
            diameter + 4.0
        } else {
            (diameter + 16.0).max(50.0)
        };
        let box_h = if label.is_empty() {
            diameter + 4.0
        } else {
            diameter + 30.0
        };
        ui.allocate_ui_with_layout(
            Vec2::new(box_w, box_h),
            egui::Layout::top_down(egui::Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.y = 1.5;
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::splat(diameter), Sense::click_and_drag());
                tag(ui, &resp, id);
                response = Some(resp.clone());
                name_slider(
                    ui,
                    &resp,
                    if label.is_empty() { "Knob" } else { label },
                    *value,
                );
                let tip = if label.is_empty() {
                    format!(
                        "Master Level: {}\nDrag vertically · Double-click to reset",
                        text(*value)
                    )
                } else {
                    format!(
                        "{label}: {}\nDrag vertically · Double-click to reset",
                        text(*value)
                    )
                };
                let resp = resp
                    .on_hover_cursor(egui::CursorIcon::ResizeVertical)
                    .on_hover_text(tip);
                if resp.dragged() {
                    let delta = -resp.drag_delta().y / 120.0;
                    let next = (*value + delta * (max - min)).clamp(min, max);
                    if (next - *value).abs() > 1e-6 {
                        *value = next;
                        changed = true;
                    }
                }
                if resp.double_clicked() && (*value - default).abs() > 1e-6 {
                    *value = default;
                    changed = true;
                }

                let norm = ((*value - min) / (max - min).max(1e-6)).clamp(0.0, 1.0);
                let c = rect.center();
                let r_track = diameter * 0.43;
                let r_body = diameter * 0.30;
                let start_a = -2.356_194_5_f32; // -135 deg from top
                let sweep = 4.712_389_f32; // 270 deg
                let cur_a = start_a + norm * sweep;
                let p = ui.painter();

                // Outer recessed track + soft glowing active arc (matches HTML Serum-style knobs)
                paint_arc(
                    p,
                    c,
                    r_track,
                    start_a,
                    start_a + sweep,
                    2.8,
                    theme::border_subtle(),
                );
                if norm > 0.005 {
                    paint_arc(p, c, r_track, start_a, cur_a, 5.2, dim_accent(accent, 42));
                    paint_arc(p, c, r_track, start_a, cur_a, 2.6, accent);
                }
                if morph_highlight {
                    paint_arc(
                        p,
                        c,
                        r_track + 2.8,
                        cur_a,
                        (cur_a + 1.0).min(start_a + sweep),
                        1.8,
                        ACCENT_MORPH,
                    );
                }

                // 3D metallic knob body: subtle drop shadow + bevel + top rim highlight
                let light = theme::is_light_mode();
                p.circle_filled(
                    c + Vec2::new(0.0, 1.5),
                    r_body + 0.5,
                    Color32::from_black_alpha(if light { 28 } else { 120 }),
                );
                let body_fill = if light {
                    if resp.hovered() || resp.dragged() {
                        tokens::LIGHT_SURFACE
                    } else {
                        Color32::from_rgb(255, 255, 255)
                    }
                } else if resp.hovered() || resp.dragged() {
                    theme::BG_SURFACE_3
                } else {
                    tokens::KNOB_BODY_DARK
                };
                p.circle(
                    c,
                    r_body,
                    body_fill,
                    Stroke::new(1.0_f32, theme::border_strong()),
                );
                p.circle_stroke(
                    c,
                    (r_body - 1.2).max(2.0),
                    Stroke::new(
                        0.8_f32,
                        if light {
                            Color32::from_black_alpha(12)
                        } else {
                            Color32::from_white_alpha(18)
                        },
                    ),
                );

                let dir = Vec2::new(cur_a.sin(), -cur_a.cos());
                p.line_segment(
                    [c + dir * (r_body * 0.22), c + dir * (r_body * 0.88)],
                    Stroke::new(2.0_f32, theme::text_primary()),
                );

                if !label.is_empty() {
                    ui.label(
                        egui::RichText::new(label)
                            .size(tokens::F_CAPTION)
                            .strong()
                            .color(theme::text_secondary()),
                    );
                    let val_str = text(*value);
                    ui.label(
                        egui::RichText::new(val_str)
                            .size(tokens::F_SMALL)
                            .monospace()
                            .color(TEXT_MUTED),
                    );
                }
            },
        );
        Shown {
            response: response.expect("the knob is always laid out"),
            event: changed.then_some(current),
        }
    }
}

fn paint_arc(
    p: &egui::Painter,
    center: Pos2,
    radius: f32,
    a0: f32,
    a1: f32,
    width: f32,
    color: Color32,
) {
    let steps = 22;
    let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let a = a0 + (i as f32 / steps as f32) * (a1 - a0);
            Pos2::new(center.x + radius * a.sin(), center.y - radius * a.cos())
        })
        .collect();
    p.add(egui::Shape::line(pts, Stroke::new(width, color)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modern_ui::components::support::drag;

    #[test]
    fn dragging_up_raises_the_value() {
        let mut edit = None;
        drag(Pos2::new(25.0, 15.0), Pos2::new(25.0, -45.0), &mut |ui| {
            let knob = Knob {
                label: "Rate",
                value: 0.2,
                min: 0.0,
                max: 1.0,
                default: 0.5,
                unit: "%",
                shown: None,
                accent: Color32::WHITE,
                diameter: 30.0,
                morph_highlight: false,
                id: None,
            };
            edit = knob.show(ui).event.or(edit);
        });
        assert!(edit.is_some_and(|v| v > 0.6), "{edit:?}");
    }
}
