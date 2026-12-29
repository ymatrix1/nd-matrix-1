//! Toggle chip and the primary call-to-action button.

use super::{classify, tag, Class, Shown};
use crate::modern_ui::theme::tokens;
use egui::{Color32, Stroke, Ui};

/// Toggle or radio chip pill.
#[derive(Debug, Clone, Copy)]
pub struct Chip<'a> {
    pub label: &'a str,
    pub active: bool,
    pub accent: Color32,
    /// Stable control id (nord-panel inventory id), recorded by [`tag`].
    pub id: Option<&'static str>,
}

impl Chip<'_> {
    pub fn show(self, ui: &mut Ui) -> Shown<()> {
        let Chip {
            label,
            active,
            accent,
            id,
        } = self;
        let light = crate::modern_ui::theme::is_light_mode();
        let fill = if active {
            let base = if crate::modern_ui::theme::studio_light() {
                (255, 255, 255)
            } else {
                let c = crate::modern_ui::theme::colors().chip_base;
                (c.r(), c.g(), c.b())
            };
            let blend =
                |b: u8, ac: u8| -> u8 { ((b as f32) * 0.82 + (ac as f32) * 0.18).round() as u8 };
            Color32::from_rgb(
                blend(base.0, accent.r()),
                blend(base.1, accent.g()),
                blend(base.2, accent.b()),
            )
        } else {
            crate::modern_ui::theme::bg_surface_2()
        };
        let stroke = if active {
            accent
        } else {
            crate::modern_ui::theme::border_subtle()
        };
        let text_color = if active {
            if light {
                let deepen = |c: u8| -> u8 { ((c as f32) * 0.62).round() as u8 };
                Color32::from_rgb(deepen(accent.r()), deepen(accent.g()), deepen(accent.b()))
            } else {
                let lift = |c: u8| -> u8 { ((c as f32) * 0.58 + 255.0 * 0.42).round() as u8 };
                Color32::from_rgb(lift(accent.r()), lift(accent.g()), lift(accent.b()))
            }
        } else {
            crate::modern_ui::theme::text_secondary()
        };
        let resp = ui
            .add(
                egui::Button::new(
                    egui::RichText::new(label)
                        .size(tokens::F_LABEL)
                        .strong()
                        .color(text_color),
                )
                .fill(fill)
                .stroke(Stroke::new(1.0_f32, stroke))
                .corner_radius(crate::modern_ui::theme::corner(tokens::R_CONTROL))
                .min_size(tokens::CHIP_MIN),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        tag(ui, &resp, id);
        classify(ui, &resp, Class::Chip);
        Shown::clicked(resp)
    }
}

/// Sky-blue call to action.
/// A button of a segmented switch or framed group, `tokens::SEGMENT_HEIGHT` high and at least
/// `width` wide. The group's frame draws the outline.
pub fn segment(ui: &mut Ui, width: f32, button: egui::Button<'_>) -> egui::Response {
    let padding = ui.spacing().button_padding;
    ui.spacing_mut().button_padding.y = 0.0;
    let resp = ui.add_sized([width, tokens::SEGMENT_HEIGHT], button);
    ui.spacing_mut().button_padding = padding;
    classify(ui, &resp, Class::Segment);
    resp
}

#[derive(Debug, Clone, Copy)]
pub struct PrimaryButton<'a> {
    pub label: &'a str,
    pub width: f32,
    pub height: f32,
    /// Stable control id (nord-panel inventory id), recorded by [`tag`].
    pub id: Option<&'static str>,
}

impl PrimaryButton<'_> {
    pub fn show(self, ui: &mut Ui) -> Shown<()> {
        let PrimaryButton {
            label,
            width,
            height,
            id,
        } = self;
        let resp = ui
            .add_sized(
                [width, height],
                egui::Button::new(
                    egui::RichText::new(label)
                        .size(tokens::F_TITLE)
                        .strong()
                        .color(crate::modern_ui::theme::ink()),
                )
                .fill(crate::modern_ui::theme::accent_piano())
                .stroke(Stroke::NONE)
                .corner_radius(crate::modern_ui::theme::corner(tokens::R_BUTTON)),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        tag(ui, &resp, id);
        Shown::clicked(resp)
    }
}

/// A one line text field as high as the buttons beside it (`tokens::TEXT_FIELD_HEIGHT`).
pub fn text_field(edit: egui::TextEdit<'_>) -> egui::TextEdit<'_> {
    const PAD_Y: i8 = 4;
    edit.margin(egui::Margin::symmetric(8, PAD_Y))
        .min_size(egui::vec2(0.0, tokens::TEXT_FIELD_HEIGHT))
        .vertical_align(egui::Align::Center)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modern_ui::components::support::click;
    use egui::Pos2;

    #[test]
    fn a_segment_and_a_text_field_take_their_token_height() {
        let ctx = egui::Context::default();
        let mut text = String::new();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let seg = segment(ui, 20.0, egui::Button::new("A"));
                assert_eq!(seg.rect.height(), tokens::SEGMENT_HEIGHT);
                let field = ui.add(text_field(egui::TextEdit::singleline(&mut text)));
                let high = field.rect.height() + 8.0;
                assert!((high - tokens::TEXT_FIELD_HEIGHT).abs() <= 0.5, "{high}");
            });
        });
    }

    #[test]
    fn a_click_is_an_event_on_both_buttons() {
        let (mut chip, mut primary) = (false, false);
        click(Pos2::new(8.0, 8.0), &mut |ui| {
            let shown = Chip {
                label: "B3",
                active: false,
                accent: Color32::WHITE,
                id: None,
            }
            .show(ui);
            chip |= shown.event.is_some();
        });
        click(Pos2::new(8.0, 8.0), &mut |ui| {
            let shown = PrimaryButton {
                label: "Go",
                width: 60.0,
                height: 24.0,
                id: None,
            }
            .show(ui);
            primary |= shown.event.is_some();
        });
        assert!(chip && primary);
    }
}
