//! The preset field of a strip header.

use super::name_button;
use super::{classify, tag, Class, Shown};
use crate::modern_ui::theme::{self, tokens};
use crate::modern_ui::theme::{dim_accent, text_muted};
use egui::{Color32, Stroke, Ui};

/// Sound selector pill with chevron; a click opens the browser. `Shown::response.rect` is its rect.
#[derive(Debug, Clone, Copy)]
pub struct SoundField<'a> {
    pub label: &'a str,
    pub accent: Color32,
    pub width: f32,
    /// Stable control id (nord-panel inventory id), recorded by [`tag`].
    pub id: Option<&'static str>,
}

impl SoundField<'_> {
    pub fn show(self, ui: &mut Ui) -> Shown<()> {
        let SoundField {
            label,
            accent,
            width: w,
            id,
        } = self;
        let (rect, resp) =
            ui.allocate_exact_size(egui::vec2(w, tokens::FIELD_HEIGHT), egui::Sense::click());
        name_button(ui, &resp, label, None);
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let p = ui.painter();
        let fill = if resp.hovered() {
            theme::bg_surface_2()
        } else {
            theme::bg_inset()
        };
        let border = if resp.hovered() {
            accent
        } else {
            dim_accent(accent, 115)
        };
        p.rect(
            rect,
            crate::modern_ui::theme::corner(tokens::R_CONTROL),
            fill,
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );
        p.text(
            egui::Pos2::new(rect.left() + 9.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(tokens::F_TITLE),
            theme::text_primary(),
        );
        // Crisp right-aligned vector down-chevron (never a literal letter 'v')
        let cx = rect.right() - 10.0;
        let cy = rect.center().y;
        let chev = [
            egui::Pos2::new(cx - 3.2, cy - 1.4),
            egui::Pos2::new(cx, cy + 1.8),
            egui::Pos2::new(cx + 3.2, cy - 1.4),
        ];
        p.add(egui::Shape::line(
            chev.to_vec(),
            Stroke::new(1.3_f32, text_muted()),
        ));
        tag(ui, &resp, id);
        classify(ui, &resp, Class::Chip);
        Shown::clicked(resp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_field_takes_the_width_it_is_given() {
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let field = SoundField {
                    label: "B3",
                    accent: Color32::WHITE,
                    width: 150.0,
                    id: None,
                };
                assert_eq!(field.show(ui).response.rect.width(), 150.0);
            });
        });
    }
}
