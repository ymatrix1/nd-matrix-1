//! Rotary arc knob. Vertical drag edits, double click resets.

mod finish;
mod format;

use super::name_slider;
use super::{tag, Shown};
use crate::modern_ui::theme::text_muted;
use crate::modern_ui::theme::{self, tokens};
use egui::{Color32, Sense, Ui, Vec2};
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
                // a knob with no text sits in the middle of its box, not at the top
                if label.is_empty() {
                    ui.add_space((box_h - diameter) / 2.0);
                }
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
                finish::paint(
                    ui.painter(),
                    finish::Face {
                        center: rect.center(),
                        diameter,
                        norm,
                        accent,
                        lifted: resp.hovered() || resp.dragged(),
                        morph_highlight,
                    },
                );

                if !label.is_empty() {
                    ui.label(
                        egui::RichText::new(label)
                            .size(tokens::F_CAPTION)
                            .family(theme::skin::active().label_family())
                            .strong()
                            .color(theme::text_secondary()),
                    );
                    let val_str = text(*value);
                    ui.label(
                        egui::RichText::new(val_str)
                            .size(tokens::F_SMALL)
                            .monospace()
                            .color(text_muted()),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modern_ui::components::support::drag;
    use egui::Pos2;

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
