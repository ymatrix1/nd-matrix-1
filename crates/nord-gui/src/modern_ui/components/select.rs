//! Dropdown selector.

use super::name_button;
use super::{tag, Shown};
use crate::modern_ui::theme::{self, tokens};
use crate::modern_ui::theme::{dim_accent, text_muted};
use egui::{Align2, Color32, FontId, Pos2, Sense, Stroke, Ui, Vec2};

/// Dropdown selector: inset pill, left-aligned text, thin chevron. The event is the picked value.
#[derive(Debug, Clone, Copy)]
pub struct Select<'a, T> {
    /// egui id salt of the popup.
    pub salt: &'a str,
    pub value: T,
    pub options: &'a [(&'a str, T)],
    pub width: f32,
    pub accent: Color32,
    /// Stable control id (nord-panel inventory id), recorded by [`tag`].
    pub id: Option<&'static str>,
}

impl<T: PartialEq + Copy> Select<'_, T> {
    pub fn show(self, ui: &mut Ui) -> Shown<T> {
        let Select {
            salt,
            value,
            options,
            width,
            accent,
            id,
        } = self;
        let mut picked = value;
        let current = &mut picked;
        let mut changed = false;
        let popup_id = ui.make_persistent_id(salt);
        let current_label = options
            .iter()
            .find(|(_, v)| v == current)
            .map(|(l, _)| *l)
            .unwrap_or("—");

        let (rect, resp) =
            ui.allocate_exact_size(Vec2::new(width, tokens::SELECT_HEIGHT), Sense::click());
        resp.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, ui.is_enabled(), current_label)
        });
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            ui.memory_mut(|m| m.toggle_popup(popup_id));
        }
        let is_open = ui.memory(|m| m.is_popup_open(popup_id));
        let p = ui.painter();
        let border = if is_open || resp.hovered() {
            accent
        } else {
            theme::border_strong()
        };
        // The pill is as high as the chips of its row; the hit area stays 24 pt.
        let face = rect.shrink2(Vec2::new(
            0.0,
            (tokens::SELECT_HEIGHT - tokens::SELECT_FACE) / 2.0,
        ));
        p.rect(
            face,
            crate::modern_ui::theme::corner(tokens::R_CONTROL),
            theme::bg_inset(),
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );
        p.text(
            Pos2::new(rect.left() + 8.0, rect.center().y),
            Align2::LEFT_CENTER,
            current_label,
            FontId::proportional(tokens::F_BODY),
            theme::text_primary(),
        );
        // Thin crisp right-aligned vector chevron (flips UP when popup is open, matching HTML)
        let cx = rect.right() - 9.0;
        let cy = rect.center().y;
        let chev = if is_open {
            vec![
                Pos2::new(cx - 3.0, cy + 1.5),
                Pos2::new(cx, cy - 1.5),
                Pos2::new(cx + 3.0, cy + 1.5),
            ]
        } else {
            vec![
                Pos2::new(cx - 3.0, cy - 1.3),
                Pos2::new(cx, cy + 1.7),
                Pos2::new(cx + 3.0, cy - 1.3),
            ]
        };
        p.add(egui::Shape::line(
            chev,
            Stroke::new(
                1.3_f32,
                if is_open {
                    crate::modern_ui::theme::accent_piano()
                } else {
                    text_muted()
                },
            ),
        ));

        egui::popup_below_widget(
            ui,
            popup_id,
            &resp,
            egui::PopupCloseBehavior::CloseOnClick,
            |ui| {
                let pop_w = width.max(122.0);
                ui.set_min_width(pop_w);
                ui.spacing_mut().item_spacing.y = 2.0;
                let sel_accent = crate::modern_ui::theme::accent_piano();
                for (lbl, val) in options {
                    let selected = *val == *current;
                    let (row_rect, row_resp) = ui.allocate_exact_size(
                        Vec2::new(pop_w, tokens::SELECT_HEIGHT),
                        Sense::click(),
                    );
                    name_button(ui, &row_resp, lbl, Some(selected));
                    let row_resp = row_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    let rp = ui.painter();
                    let fill = if selected {
                        dim_accent(sel_accent, 36)
                    } else if row_resp.hovered() {
                        theme::bg_surface_2()
                    } else {
                        Color32::TRANSPARENT
                    };
                    if fill != Color32::TRANSPARENT {
                        rp.rect_filled(
                            row_rect,
                            crate::modern_ui::theme::corner(tokens::R_CONTROL),
                            fill,
                        );
                    }
                    rp.text(
                        Pos2::new(row_rect.left() + 9.0, row_rect.center().y),
                        Align2::LEFT_CENTER,
                        *lbl,
                        FontId::proportional(tokens::F_TITLE),
                        if selected {
                            sel_accent
                        } else if row_resp.hovered() {
                            theme::text_primary()
                        } else {
                            theme::text_secondary()
                        },
                    );
                    if selected {
                        let rx = row_rect.right() - 12.0;
                        let ry = row_rect.center().y;
                        rp.add(egui::Shape::line(
                            vec![
                                Pos2::new(rx - 3.5, ry),
                                Pos2::new(rx - 1.0, ry + 2.8),
                                Pos2::new(rx + 4.0, ry - 3.0),
                            ],
                            Stroke::new(1.5_f32, sel_accent),
                        ));
                    }
                    if row_resp.clicked() {
                        if !selected {
                            *current = *val;
                            changed = true;
                        }
                        ui.memory_mut(|m| m.close_popup());
                    }
                }
            },
        );
        tag(ui, &resp, id);
        Shown {
            response: resp,
            event: changed.then_some(picked),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picking_a_row_reports_its_value() {
        let ctx = egui::Context::default();
        let (mut picked, mut row) = (None, Pos2::ZERO);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        for step in 0..8 {
            let at = if step < 4 { Pos2::new(40.0, 20.0) } else { row };
            let events = match step % 4 {
                0 => vec![egui::Event::PointerMoved(at)],
                1 => vec![button(at, true)],
                2 => vec![button(at, false)],
                _ => Vec::new(),
            };
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let out = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let select = Select {
                        salt: "test",
                        value: 0,
                        options: &[("Off", 0), ("Chorus", 1)],
                        width: 96.0,
                        accent: Color32::WHITE,
                        id: None,
                    };
                    picked = select.show(ui).event.or(picked);
                });
            });
            for s in &out.shapes {
                if let egui::Shape::Text(t) = &s.shape {
                    if t.galley.text() == "Chorus" {
                        row = t.pos + t.galley.size() / 2.0;
                    }
                }
            }
        }
        assert_eq!(picked, Some(1));
    }
}
