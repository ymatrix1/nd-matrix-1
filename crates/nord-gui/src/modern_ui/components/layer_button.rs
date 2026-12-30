//! `A`/`B`/`C` layer select button.

use super::{classify, tag, Class, Shown};
use crate::modern_ui::theme::{self, tokens};
use crate::modern_ui::theme::{dim_accent, text_muted};
use egui::{Color32, Stroke, Ui};

/// Square layer letter, lit when the bay edits that layer.
#[derive(Debug, Clone, Copy)]
pub struct LayerButton<'a> {
    pub label: &'a str,
    pub active: bool,
    pub accent: Color32,
    /// Stable control id (nord-panel inventory id), recorded by [`tag`].
    pub id: Option<&'static str>,
}

impl LayerButton<'_> {
    pub fn show(self, ui: &mut Ui) -> Shown<()> {
        let LayerButton {
            label,
            active,
            accent,
            id,
        } = self;
        let fill = if active {
            dim_accent(accent, 32)
        } else {
            theme::bg_inset()
        };
        let border = if active {
            accent
        } else {
            theme::border_subtle()
        };
        let txt = if active {
            theme::text_primary()
        } else {
            text_muted()
        };
        // no padding: with the theme's the button grows past its token and off its column
        let padding = std::mem::take(&mut ui.spacing_mut().button_padding);
        let resp = ui
            .add_sized(
                tokens::LAYER_LETTER,
                egui::Button::new(
                    egui::RichText::new(label)
                        .size(tokens::F_CAPTION)
                        .strong()
                        .color(txt),
                )
                .fill(fill)
                .stroke(Stroke::new(1.0_f32, border))
                .corner_radius(crate::modern_ui::theme::corner(tokens::R_SLOT)),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        ui.spacing_mut().button_padding = padding;
        tag(ui, &resp, id);
        classify(ui, &resp, Class::Segment);
        Shown::clicked(resp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modern_ui::components::support::click;
    use egui::Pos2;

    #[test]
    fn a_click_selects() {
        let mut hit = false;
        click(Pos2::new(10.0, 9.0), &mut |ui| {
            let letter = LayerButton {
                label: "A",
                active: false,
                accent: Color32::WHITE,
                id: None,
            };
            hit |= letter.show(ui).event.is_some();
        });
        assert!(hit);
    }
}
