//! The small controls under a layer column: KB zones, pedal and routing flags, octave.

use super::{classify, name_button, tag, Class};
use crate::modern_ui::theme::{self, dim_accent, text_muted, tokens};
use egui::{Color32, Stroke, Ui};

/// The four KB zone buttons `1 2 3 4`. The event is the clicked zone, `0..4`.
#[derive(Debug, Clone, Copy)]
pub struct ZoneButtons {
    pub lit: [bool; 4],
    pub accent: Color32,
    pub split_on: bool,
    /// Stable control id (nord-panel inventory id), recorded by [`tag`].
    pub id: Option<&'static str>,
}

impl ZoneButtons {
    pub fn show(self, ui: &mut Ui) -> Option<u8> {
        let ZoneButtons {
            lit,
            accent,
            split_on,
            id,
        } = self;
        let mut event = None;
        ui.allocate_ui_with_layout(
            egui::vec2(tokens::STRIP_WIDTH, tokens::ZONE_BUTTON.y),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for z in 0..4u8 {
                    let on = lit[z as usize];
                    let (rect, resp) =
                        ui.allocate_exact_size(tokens::ZONE_BUTTON, egui::Sense::click());
                    let zone = format!("Zone {}", z + 1);
                    name_button(ui, &resp, &zone, Some(on));
                    classify(ui, &resp, Class::Mini);
                    tag(ui, &resp, id);
                    let resp = resp
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(if split_on {
                            "KB Zone of the focused layer"
                        } else {
                            "KB Zone of the focused layer (zones apply once a Split is on)"
                        });
                    let fill = if on { accent } else { theme::bg_inset() };
                    let border = if on { accent } else { theme::border_subtle() };
                    let txt = if on {
                        crate::modern_ui::theme::ink()
                    } else {
                        text_muted()
                    };
                    let p = ui.painter();
                    p.rect(
                        rect,
                        crate::modern_ui::theme::corner(tokens::R_TINY),
                        fill,
                        Stroke::new(1.0_f32, border),
                        egui::StrokeKind::Inside,
                    );
                    p.text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("{}", z + 1),
                        egui::FontId::proportional(tokens::F_SMALL),
                        txt,
                    );
                    if resp.clicked() {
                        event = Some(z);
                    }
                }
            },
        );
        event
    }
}

/// The `Sus`, `PB` and `Aux` toggles. The event is the index of the clicked one.
#[derive(Debug, Clone, Copy)]
pub struct PedalFlags {
    pub on: [bool; 3],
    pub accent: Color32,
    /// Stable control id (nord-panel inventory id), recorded by [`tag`].
    pub id: Option<&'static str>,
}

impl PedalFlags {
    pub fn show(self, ui: &mut Ui) -> Option<usize> {
        let PedalFlags { on, accent, id } = self;
        let mut event = None;
        ui.allocate_ui_with_layout(
            egui::vec2(tokens::STRIP_WIDTH, tokens::ZONE_BUTTON.y),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (i, lbl) in ["Sus", "PB", "Aux"].into_iter().enumerate() {
                    let active = on[i];
                    let (rect, resp) =
                        ui.allocate_exact_size(tokens::FLAG_BUTTON, egui::Sense::click());
                    name_button(ui, &resp, lbl, Some(active));
                    classify(ui, &resp, Class::Mini);
                    tag(ui, &resp, id);
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    let fill = if active {
                        dim_accent(accent, 48)
                    } else {
                        theme::bg_surface_2()
                    };
                    let border = if active {
                        accent
                    } else {
                        theme::border_subtle()
                    };
                    let txt = if active {
                        theme::text_primary()
                    } else {
                        theme::text_secondary()
                    };
                    let p = ui.painter();
                    p.rect(
                        rect,
                        crate::modern_ui::theme::corner(tokens::R_TINY),
                        fill,
                        Stroke::new(1.0_f32, border),
                        egui::StrokeKind::Inside,
                    );
                    p.text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        lbl,
                        egui::FontId::proportional(tokens::F_TINY),
                        txt,
                    );
                    if resp.clicked() {
                        event = Some(i);
                    }
                }
            },
        );
        event
    }
}

/// `- +0 +` octave shift, `-2..=2`. The event is the new value.
#[derive(Debug, Clone, Copy)]
pub struct OctaveStepper {
    pub value: i8,
    /// Stable control id (nord-panel inventory id), recorded by [`tag`].
    pub id: Option<&'static str>,
}

impl OctaveStepper {
    pub fn show(self, ui: &mut Ui) -> Option<i8> {
        let OctaveStepper { mut value, id } = self;
        let mut event = None;
        ui.allocate_ui_with_layout(
            egui::vec2(tokens::STRIP_WIDTH, tokens::LAYER_LETTER.y),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                // no padding: `-` and `+` are one size whatever their glyph
                ui.spacing_mut().button_padding = egui::Vec2::ZERO;
                let step = |ui: &mut Ui, text: &str| {
                    let resp = ui
                        .add_sized(
                            tokens::STEP_BUTTON,
                            egui::Button::new(
                                egui::RichText::new(text).size(tokens::F_CAPTION).strong(),
                            )
                            .fill(theme::bg_surface_2())
                            .corner_radius(crate::modern_ui::theme::corner(tokens::R_TINY)),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    tag(ui, &resp, id);
                    classify(ui, &resp, Class::Segment);
                    resp.clicked()
                };
                if step(ui, "-") {
                    value = (value - 1).clamp(-2, 2);
                    event = Some(value);
                }
                let (oct_rect, _) =
                    ui.allocate_exact_size(tokens::OCTAVE_LABEL, egui::Sense::hover());
                ui.painter().text(
                    oct_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("{value:+}"),
                    egui::FontId::monospace(tokens::F_CAPTION),
                    theme::text_primary(),
                );
                if step(ui, "+") {
                    value = (value + 1).clamp(-2, 2);
                    event = Some(value);
                }
            },
        );
        event
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resting_strip_reports_no_event() {
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let zones = ZoneButtons {
                    lit: [false; 4],
                    accent: Color32::WHITE,
                    split_on: false,
                    id: None,
                };
                assert_eq!(zones.show(ui), None);
                let flags = PedalFlags {
                    on: [true, false, false],
                    accent: Color32::WHITE,
                    id: None,
                };
                assert_eq!(flags.show(ui), None);
                assert_eq!(OctaveStepper { value: 0, id: None }.show(ui), None);
            });
        });
    }
}
