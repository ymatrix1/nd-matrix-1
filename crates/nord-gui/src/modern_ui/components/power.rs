//! Round power toggles. The event is the new on state.

use super::name_button;
use super::{tag, Shown};
use crate::modern_ui::theme::{self, tokens};
use crate::modern_ui::theme::{dim_accent, text_muted};
use egui::{Color32, Pos2, Sense, Stroke, Ui, Vec2};
use std::f32::consts::PI;

/// Section power toggle (strip header).
#[derive(Debug, Clone, Copy)]
pub struct PowerButton {
    pub on: bool,
    pub accent: Color32,
    /// Stable control id (nord-panel inventory id), recorded by [`tag`].
    pub id: Option<&'static str>,
}

impl PowerButton {
    pub fn show(self, ui: &mut Ui) -> Shown<bool> {
        let PowerButton { on, accent, id } = self;
        let mut value = on;
        let on = &mut value;
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(tokens::POWER), Sense::click());
        name_button(ui, &resp, "Power", Some(*on));
        let resp = resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Toggle section power on/off");
        if resp.clicked() {
            *on = !*on;
        }
        let p = ui.painter();
        let c = rect.center();
        let bg = if *on {
            dim_accent(accent, 42)
        } else {
            theme::bg_inset()
        };
        let stroke_c = if *on { accent } else { theme::border_strong() };
        let icon_c = if *on { accent } else { text_muted() };
        p.circle(c, 10.0, bg, Stroke::new(1.2_f32, stroke_c));
        // Open arc (bottom ~270 deg) + top vertical stem.
        let r = 4.8;
        let pts: Vec<Pos2> = (0..=18)
            .map(|i| {
                let a = -PI * 0.25 + (i as f32 / 18.0) * (PI * 1.5);
                Pos2::new(c.x + r * a.cos(), c.y + r * a.sin())
            })
            .collect();
        p.add(egui::Shape::line(pts, Stroke::new(1.6_f32, icon_c)));
        p.line_segment(
            [Pos2::new(c.x, c.y - 5.6), Pos2::new(c.x, c.y - 0.8)],
            Stroke::new(1.7_f32, icon_c),
        );
        tag(ui, &resp, id);
        let event = resp.clicked().then_some(value);
        Shown {
            response: resp,
            event,
        }
    }
}

/// Compact power toggle of one layer column.
#[derive(Debug, Clone, Copy)]
pub struct LayerPower {
    pub on: bool,
    pub accent: Color32,
    /// Stable control id (nord-panel inventory id), recorded by [`tag`].
    pub id: Option<&'static str>,
}

impl LayerPower {
    pub fn show(self, ui: &mut Ui) -> Shown<bool> {
        let LayerPower { on, accent, id } = self;
        let mut value = on;
        let on = &mut value;
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(tokens::LAYER_POWER), Sense::click());
        name_button(ui, &resp, "Layer power", Some(*on));
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            *on = !*on;
        }
        let p = ui.painter();
        let c = rect.center();
        let bg = if *on {
            dim_accent(accent, 42)
        } else {
            theme::bg_inset()
        };
        let stroke_c = if *on { accent } else { theme::border_strong() };
        let icon_c = if *on { accent } else { text_muted() };
        p.circle(c, 8.2, bg, Stroke::new(1.1_f32, stroke_c));
        let r = 3.8;
        let pts: Vec<Pos2> = (0..=14)
            .map(|i| {
                let a = -PI * 0.25 + (i as f32 / 14.0) * (PI * 1.5);
                Pos2::new(c.x + r * a.cos(), c.y + r * a.sin())
            })
            .collect();
        p.add(egui::Shape::line(pts, Stroke::new(1.4_f32, icon_c)));
        p.line_segment(
            [Pos2::new(c.x, c.y - 4.5), Pos2::new(c.x, c.y - 0.6)],
            Stroke::new(1.5_f32, icon_c),
        );
        tag(ui, &resp, id);
        let event = resp.clicked().then_some(value);
        Shown {
            response: resp,
            event,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modern_ui::components::support::click;

    #[test]
    fn a_click_reports_the_new_state() {
        let (mut section, mut layer) = (None, None);
        let accent = Color32::WHITE;
        click(Pos2::new(11.0, 11.0), &mut |ui| {
            let power = PowerButton {
                on: false,
                accent,
                id: None,
            };
            section = power.show(ui).event.or(section);
        });
        click(Pos2::new(9.0, 9.0), &mut |ui| {
            let power = LayerPower {
                on: true,
                accent,
                id: None,
            };
            layer = power.show(ui).event.or(layer);
        });
        assert_eq!((section, layer), (Some(true), Some(false)));
    }
}
