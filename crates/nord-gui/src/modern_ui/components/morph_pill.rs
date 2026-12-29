//! Morph source capsule.

use super::name_button;
use super::{classify, tag, Class, Shown};
use crate::modern_ui::theme::{self, tokens};
use crate::modern_ui::theme::{accent_morph, dim_accent};
use egui::{Align2, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2};

/// Capsule with LED, label and live level bar.
#[derive(Debug, Clone, Copy)]
pub struct MorphPill<'a> {
    pub label: &'a str,
    pub active: bool,
    pub assigning: bool,
    pub level: f32,
    /// Stable control id (nord-panel inventory id), recorded by [`tag`].
    pub id: Option<&'static str>,
}

impl MorphPill<'_> {
    pub fn show(self, ui: &mut Ui) -> Shown<()> {
        let MorphPill {
            label,
            active,
            assigning,
            level,
            id,
        } = self;
        let w = tokens::MORPH_PILL.x;
        let (rect, resp) =
            ui.allocate_exact_size(Vec2::new(w, tokens::MORPH_PILL.y), Sense::click());
        name_button(ui, &resp, label, Some(assigning));
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let p = ui.painter();
        let fill = if assigning {
            dim_accent(accent_morph(), 48)
        } else if active {
            dim_accent(accent_morph(), 22)
        } else {
            theme::bg_inset()
        };
        let border = if assigning {
            accent_morph()
        } else if active || resp.hovered() {
            dim_accent(accent_morph(), 150)
        } else {
            theme::border_subtle()
        };
        p.rect(
            rect,
            crate::modern_ui::theme::corner(tokens::R_PILL),
            fill,
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );
        // Cyan LED dot
        p.circle_filled(
            Pos2::new(rect.left() + 10.0, rect.center().y),
            2.7,
            accent_morph(),
        );
        // Label
        p.text(
            Pos2::new(rect.left() + 18.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(tokens::F_LABEL),
            if assigning || active {
                theme::text_primary()
            } else {
                theme::text_secondary()
            },
        );
        // Mini horizontal level track + cyan bar on right
        let bar = Rect::from_min_size(
            Pos2::new(rect.right() - 25.0, rect.center().y - 1.5),
            Vec2::new(17.0, 3.0),
        );
        let track_bg = if theme::studio_light() {
            tokens::METER_TRACK_LIGHT
        } else {
            theme::colors().meter_track
        };
        p.rect_filled(
            bar,
            crate::modern_ui::theme::corner(tokens::R_BAR),
            track_bg,
        );
        let fill_w = (level.clamp(0.0, 1.0) * bar.width()).max(if active { 4.0 } else { 0.0 });
        if fill_w > 0.5 {
            p.rect_filled(
                Rect::from_min_size(bar.min, Vec2::new(fill_w, 3.0)),
                crate::modern_ui::theme::corner(tokens::R_BAR),
                accent_morph(),
            );
        }
        tag(ui, &resp, id);
        classify(ui, &resp, Class::Chip);
        Shown::clicked(resp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modern_ui::components::support::click;

    #[test]
    fn a_click_on_the_capsule_is_an_event() {
        let mut hit = false;
        click(Pos2::new(50.0, 11.0), &mut |ui| {
            let pill = MorphPill {
                label: "Mod Wheel",
                active: false,
                assigning: false,
                level: 0.0,
                id: None,
            };
            hit |= pill.show(ui).event.is_some();
        });
        assert!(hit);
    }
}
