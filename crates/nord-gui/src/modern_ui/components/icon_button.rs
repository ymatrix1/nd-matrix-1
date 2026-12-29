//! Vector-painted square icon buttons (no font glyphs).

use super::name_button;
use super::{tag, Shown};
use crate::modern_ui::theme::{self, tokens};
use crate::modern_ui::theme::{accent_gold, dim_accent, text_muted};
use egui::{Pos2, Sense, Stroke, Ui, Vec2};
use std::f32::consts::PI;

/// Favorite toggle.
#[derive(Debug, Clone, Copy)]
pub struct StarButton {
    pub active: bool,
    /// Stable control id (nord-panel inventory id), recorded by [`tag`].
    pub id: Option<&'static str>,
}

impl StarButton {
    pub fn show(self, ui: &mut Ui) -> Shown<()> {
        let StarButton { active, id } = self;
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(tokens::ICON_BUTTON), Sense::click());
        name_button(ui, &resp, "Favorite", Some(active));
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let p = ui.painter();
        let bg = if active {
            dim_accent(accent_gold(), 30)
        } else if resp.hovered() {
            theme::bg_surface_3()
        } else {
            theme::bg_surface_2()
        };
        let border = if active {
            accent_gold()
        } else {
            theme::border_subtle()
        };
        p.rect(
            rect,
            crate::modern_ui::theme::corner(tokens::R_CONTROL),
            bg,
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );
        let c = rect.center();
        let mut pts = Vec::with_capacity(10);
        for i in 0..10 {
            let a = -PI * 0.5 + (i as f32) * (PI / 5.0);
            let r = if i % 2 == 0 { 6.2 } else { 2.7 };
            pts.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
        }
        if active {
            p.add(egui::Shape::convex_polygon(
                pts.clone(),
                accent_gold(),
                Stroke::NONE,
            ));
        }
        pts.push(pts[0]);
        p.add(egui::Shape::line(
            pts,
            Stroke::new(1.2_f32, if active { accent_gold() } else { text_muted() }),
        ));
        tag(ui, &resp, id);
        Shown::clicked(resp)
    }
}

/// Dialog close.
#[derive(Debug, Clone, Copy)]
pub struct CloseButton {
    /// Stable control id (nord-panel inventory id), recorded by [`tag`].
    pub id: Option<&'static str>,
}

impl CloseButton {
    pub fn show(self, ui: &mut Ui) -> Shown<()> {
        let CloseButton { id } = self;
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(tokens::ICON_BUTTON), Sense::click());
        name_button(ui, &resp, "Close", None);
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let p = ui.painter();
        let bg = if resp.hovered() {
            theme::bg_surface_3()
        } else {
            theme::bg_surface_2()
        };
        p.rect(
            rect,
            crate::modern_ui::theme::corner(tokens::R_CONTROL),
            bg,
            Stroke::new(1.0_f32, theme::border_subtle()),
            egui::StrokeKind::Inside,
        );
        let c = rect.center();
        let fg = if resp.hovered() {
            theme::text_primary()
        } else {
            theme::text_secondary()
        };
        let d = 4.2;
        p.line_segment(
            [Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)],
            Stroke::new(1.6_f32, fg),
        );
        p.line_segment(
            [Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)],
            Stroke::new(1.6_f32, fg),
        );
        tag(ui, &resp, id);
        Shown::clicked(resp)
    }
}

/// Takes a row out of a list. `label` names it for the tooltip and screen readers.
#[derive(Debug, Clone, Copy)]
pub struct RemoveButton<'a> {
    pub label: &'a str,
}

impl RemoveButton<'_> {
    pub fn show(self, ui: &mut Ui) -> Shown<()> {
        let RemoveButton { label } = self;
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
        name_button(ui, &resp, label, None);
        let resp = resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(label);
        let warn = theme::accent_warn();
        let (fill, border, ink) = if resp.hovered() {
            (dim_accent(warn, 38), warn, warn)
        } else {
            (theme::bg_surface_2(), theme::border_subtle(), text_muted())
        };
        let p = ui.painter();
        p.rect(
            rect,
            crate::modern_ui::theme::corner(tokens::R_CONTROL),
            fill,
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );
        let c = rect.center();
        let d = 3.8;
        for dy in [d, -d] {
            p.line_segment(
                [Pos2::new(c.x - d, c.y - dy), Pos2::new(c.x + d, c.y + dy)],
                Stroke::new(1.5_f32, ink),
            );
        }
        Shown::clicked(resp)
    }
}

/// Undo.
#[derive(Debug, Clone, Copy)]
pub struct UndoButton {
    /// Stable control id (nord-panel inventory id), recorded by [`tag`].
    pub id: Option<&'static str>,
}

impl UndoButton {
    pub fn show(self, ui: &mut Ui) -> Shown<()> {
        let UndoButton { id } = self;
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(tokens::ICON_BUTTON), Sense::click());
        name_button(ui, &resp, "Undo", None);
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let p = ui.painter();
        let bg = if resp.hovered() {
            theme::bg_surface_3()
        } else {
            theme::bg_surface_2()
        };
        p.rect(
            rect,
            crate::modern_ui::theme::corner(tokens::R_CONTROL),
            bg,
            Stroke::new(1.0_f32, theme::border_subtle()),
            egui::StrokeKind::Inside,
        );
        let c = rect.center();
        let fg = if resp.hovered() {
            theme::text_primary()
        } else {
            theme::text_secondary()
        };
        let arc: Vec<Pos2> = (0..=10)
            .map(|i| {
                let a = -PI * 0.85 + (i as f32 / 10.0) * (PI * 0.95);
                Pos2::new(c.x + 1.0 + 4.2 * a.cos(), c.y + 1.2 + 4.2 * a.sin())
            })
            .collect();
        p.add(egui::Shape::line(arc, Stroke::new(1.6_f32, fg)));
        p.line_segment(
            [
                Pos2::new(c.x - 4.2, c.y - 2.0),
                Pos2::new(c.x - 1.5, c.y - 4.2),
            ],
            Stroke::new(1.5_f32, fg),
        );
        p.line_segment(
            [
                Pos2::new(c.x - 4.2, c.y - 2.0),
                Pos2::new(c.x - 1.2, c.y - 0.5),
            ],
            Stroke::new(1.5_f32, fg),
        );
        tag(ui, &resp, id);
        Shown::clicked(resp)
    }
}

/// Settings.
#[derive(Debug, Clone, Copy)]
pub struct GearButton {
    pub active: bool,
    /// Stable control id (nord-panel inventory id), recorded by [`tag`].
    pub id: Option<&'static str>,
}

impl GearButton {
    pub fn show(self, ui: &mut Ui) -> Shown<()> {
        let GearButton { active, id } = self;
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(tokens::ICON_BUTTON), Sense::click());
        name_button(ui, &resp, "Settings", None);
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let p = ui.painter();
        let bg = if active || resp.hovered() {
            theme::bg_surface_3()
        } else {
            theme::bg_surface_2()
        };
        p.rect(
            rect,
            crate::modern_ui::theme::corner(tokens::R_CONTROL),
            bg,
            Stroke::new(
                1.0_f32,
                if active {
                    theme::text_primary()
                } else {
                    theme::border_subtle()
                },
            ),
            egui::StrokeKind::Inside,
        );
        let c = rect.center();
        let fg = if active || resp.hovered() {
            theme::text_primary()
        } else {
            theme::text_secondary()
        };
        for i in 0..8 {
            let a = (i as f32) * (PI / 4.0);
            let p0 = Pos2::new(c.x + 4.3 * a.cos(), c.y + 4.3 * a.sin());
            let p1 = Pos2::new(c.x + 6.4 * a.cos(), c.y + 6.4 * a.sin());
            p.line_segment([p0, p1], Stroke::new(1.7_f32, fg));
        }
        p.circle_stroke(c, 4.2, Stroke::new(1.5_f32, fg));
        p.circle_stroke(c, 1.8, Stroke::new(1.1_f32, fg));
        tag(ui, &resp, id);
        Shown::clicked(resp)
    }
}

/// Previous or next program.
#[derive(Debug, Clone, Copy)]
pub struct StepButton {
    pub right: bool,
    /// Stable control id (nord-panel inventory id), recorded by [`tag`].
    pub id: Option<&'static str>,
}

impl StepButton {
    pub fn show(self, ui: &mut Ui) -> Shown<()> {
        let StepButton { right, id } = self;
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(tokens::ICON_BUTTON), Sense::click());
        name_button(ui, &resp, if right { "Next" } else { "Previous" }, None);
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let p = ui.painter();
        let bg = if resp.hovered() {
            theme::bg_surface_3()
        } else {
            theme::bg_surface_2()
        };
        p.rect(
            rect,
            crate::modern_ui::theme::corner(tokens::R_CONTROL),
            bg,
            Stroke::new(1.0_f32, theme::border_subtle()),
            egui::StrokeKind::Inside,
        );
        let c = rect.center();
        let fg = if resp.hovered() {
            theme::text_primary()
        } else {
            theme::text_secondary()
        };
        let pts = if right {
            vec![
                Pos2::new(c.x - 2.5, c.y - 4.0),
                Pos2::new(c.x + 3.5, c.y),
                Pos2::new(c.x - 2.5, c.y + 4.0),
            ]
        } else {
            vec![
                Pos2::new(c.x + 2.5, c.y - 4.0),
                Pos2::new(c.x - 3.5, c.y),
                Pos2::new(c.x + 2.5, c.y + 4.0),
            ]
        };
        p.add(egui::Shape::convex_polygon(pts, fg, Stroke::NONE));
        tag(ui, &resp, id);
        Shown::clicked(resp)
    }
}

/// Dark and light theme switch.
#[derive(Debug, Clone, Copy)]
pub struct ThemeButton {
    pub light_mode: bool,
    /// Stable control id (nord-panel inventory id), recorded by [`tag`].
    pub id: Option<&'static str>,
}

impl ThemeButton {
    pub fn show(self, ui: &mut Ui) -> Shown<()> {
        let ThemeButton { light_mode, id } = self;
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(tokens::ICON_BUTTON), Sense::click());
        name_button(ui, &resp, "Theme", None);
        let resp = resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(if light_mode {
                "Switch to Dark Obsidian theme"
            } else {
                "Switch to Studio Light theme"
            });
        let p = ui.painter();
        let bg = if resp.hovered() {
            crate::modern_ui::theme::bg_surface_3()
        } else {
            crate::modern_ui::theme::bg_surface_2()
        };
        let border = if resp.hovered() {
            crate::modern_ui::theme::border_strong()
        } else {
            crate::modern_ui::theme::border_subtle()
        };
        p.rect(
            rect,
            crate::modern_ui::theme::corner(tokens::R_CONTROL),
            bg,
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );
        let c = rect.center();
        if light_mode {
            // Crescent Moon icon (click to switch to Dark mode)
            let ink = tokens::SLATE_DARK;
            p.circle_filled(c, 5.2, ink);
            p.circle_filled(Pos2::new(c.x + 2.6, c.y - 1.8), 4.4, bg);
        } else {
            // Sun icon with 8 crisp rays (click to switch to Light mode)
            let sun_c = crate::modern_ui::theme::accent_gold();
            p.circle_stroke(c, 3.3, Stroke::new(1.3_f32, sun_c));
            for i in 0..8 {
                let a = (i as f32) * (PI / 4.0);
                let p1 = Pos2::new(c.x + 5.2 * a.cos(), c.y + 5.2 * a.sin());
                let p2 = Pos2::new(c.x + 7.2 * a.cos(), c.y + 7.2 * a.sin());
                p.line_segment([p1, p2], Stroke::new(1.25_f32, sun_c));
            }
        }
        tag(ui, &resp, id);
        Shown::clicked(resp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modern_ui::components::support::click;

    #[test]
    fn each_square_button_answers_a_click() {
        type Show = fn(&mut Ui) -> Shown<()>;
        let buttons: [Show; 6] = [
            |ui| {
                StarButton {
                    active: false,
                    id: None,
                }
                .show(ui)
            },
            |ui| CloseButton { id: None }.show(ui),
            |ui| UndoButton { id: None }.show(ui),
            |ui| {
                GearButton {
                    active: false,
                    id: None,
                }
                .show(ui)
            },
            |ui| {
                StepButton {
                    right: true,
                    id: None,
                }
                .show(ui)
            },
            |ui| {
                ThemeButton {
                    light_mode: false,
                    id: None,
                }
                .show(ui)
            },
        ];
        for (i, show) in buttons.into_iter().enumerate() {
            let mut hit = false;
            click(Pos2::new(12.0, 12.0), &mut |ui| {
                hit |= show(ui).event.is_some()
            });
            assert!(hit, "button {i}");
        }
    }
}
