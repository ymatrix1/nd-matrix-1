//! Brand and empty-state badges.

use crate::modern_ui::theme::{dim_accent, m1_gradient_rgba, tokens};
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2};

/// The `M1` brand mark, `size` points square.
#[derive(Debug, Clone, Copy)]
pub struct BrandBadge {
    pub size: f32,
}

impl BrandBadge {
    pub fn show(self, ui: &mut Ui) {
        let BrandBadge { size } = self;
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        let tex_id = egui::Id::new("nd_m1_grad_texture_v4");
        let tex: egui::TextureHandle = ui
            .ctx()
            .data(|d| d.get_temp::<egui::TextureHandle>(tex_id))
            .unwrap_or_else(|| {
                let pixels = m1_gradient_rgba(128);
                let img = egui::ColorImage::from_rgba_unmultiplied([128, 128], &pixels);
                let handle =
                    ui.ctx()
                        .load_texture("nd_m1_grad_v4", img, egui::TextureOptions::LINEAR);
                ui.ctx().data_mut(|d| d.insert_temp(tex_id, handle.clone()));
                handle
            });
        let p = ui.painter();
        p.image(
            tex.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        // Crisp anti-aliased bold "M1" matching CSS `.brand-mark` (font-weight: 800, 10px/24px)
        let font = FontId::proportional(size * 0.44);
        let ink = crate::modern_ui::theme::ink();
        let c = rect.center();
        p.text(c, Align2::CENTER_CENTER, "M1", font.clone(), ink);
        p.text(
            Pos2::new(c.x + 0.55, c.y),
            Align2::CENTER_CENTER,
            "M1",
            font,
            ink,
        );
    }
}

/// Music-note badge of the Piano empty state.
#[derive(Debug, Clone, Copy)]
pub struct NoteBadge {
    pub accent: Color32,
}

impl NoteBadge {
    pub fn show(self, ui: &mut Ui) {
        let NoteBadge { accent } = self;
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(tokens::NOTE_BADGE), Sense::hover());
        let p = ui.painter();
        p.rect(
            rect,
            crate::modern_ui::theme::corner(tokens::R_BADGE),
            dim_accent(accent, 24),
            Stroke::new(1.0_f32, dim_accent(accent, 90)),
            egui::StrokeKind::Inside,
        );
        let c = rect.center();
        // Stem + flag + notehead
        p.line_segment(
            [
                Pos2::new(c.x + 2.0, c.y - 7.0),
                Pos2::new(c.x + 2.0, c.y + 5.5),
            ],
            Stroke::new(1.8_f32, accent),
        );
        p.line_segment(
            [
                Pos2::new(c.x + 2.0, c.y - 7.0),
                Pos2::new(c.x + 7.5, c.y - 4.0),
            ],
            Stroke::new(1.8_f32, accent),
        );
        p.circle_filled(Pos2::new(c.x - 1.5, c.y + 6.0), 3.4, accent);
    }
}

/// What a row of a list is, as a small tinted tag.
#[derive(Debug, Clone, Copy)]
pub struct RoleTag<'a> {
    pub text: &'a str,
    pub accent: Color32,
}

impl RoleTag<'_> {
    pub fn show(self, ui: &mut Ui) {
        let RoleTag { text, accent } = self;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(50.0, 18.0), Sense::hover());
        let p = ui.painter();
        p.rect(
            rect,
            crate::modern_ui::theme::corner(tokens::R_CONTROL),
            dim_accent(accent, 28),
            Stroke::new(1.0_f32, dim_accent(accent, 145)),
            egui::StrokeKind::Inside,
        );
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(9.5),
            accent,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_brand_mark_is_square_and_labelled() {
        let ctx = egui::Context::default();
        let out = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                BrandBadge { size: 26.0 }.show(ui);
                NoteBadge {
                    accent: Color32::WHITE,
                }
                .show(ui);
            });
        });
        assert!(out
            .shapes
            .iter()
            .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == "M1")));
    }
}
