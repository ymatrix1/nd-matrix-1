//! "Setup Needed" banner under the top bar.

use crate::modern_ui::theme::{self, accent_organ, accent_piano, tokens};
use crate::modern_ui::widgets::close_icon_button;
use crate::modern_ui::ModernUiState;
use egui::{Color32, Stroke, Vec2};

pub(in crate::modern_ui) fn render_setup_banner(
    ctx: &egui::Context,
    modern: &mut ModernUiState,
    fw_ok: bool,
    bank_ok: bool,
) {
    // 1b. Optional Setup Needed Banner (when wizard was dismissed before loading both)
    let show_banner =
        !(modern.setup_wizard_open || modern.setup_banner_dismissed || (fw_ok && bank_ok));
    if show_banner {
        let banner_fill = if theme::studio_light() {
            Color32::from_rgb(254, 243, 199)
        } else {
            theme::colors().banner
        };
        egui::TopBottomPanel::top("ndm1_setup_banner")
        .frame(
            egui::Frame::NONE
                .fill(banner_fill)
                .stroke(Stroke::new(1.0_f32, theme::colors().banner_edge))
                .inner_margin(egui::Margin::symmetric(10, 5)),
        )
        .show(ctx, |ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), 24.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    // Rounded amber-bordered "Setup Needed" capsule pill, optically centered
                    let (pill_rect, _) =
                        ui.allocate_exact_size(Vec2::new(86.0, 20.0), egui::Sense::hover());
                    let p = ui.painter();
                    p.rect(
                        pill_rect,
                        crate::modern_ui::theme::corner(10),
                        theme::dim_accent(accent_organ(), 34),
                        Stroke::new(1.0_f32, accent_organ()),
                        egui::StrokeKind::Inside,
                    );
                    p.text(
                        pill_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "Setup Needed",
                        egui::FontId::proportional(10.0),
                        accent_organ(),
                    );
                    ui.label(
                        egui::RichText::new("Organ & Analog Synth")
                            .size(11.0)
                            .strong()
                            .color(theme::text_primary()),
                    );
                    let msg = if !fw_ok {
                        "are ready now. Load your Firmware updater & a sound library to unlock full DSP & Piano samples."
                    } else {
                        "are ready now. Load a sound library to unlock Piano samples & Factory Programs."
                    };
                    // Room for the two buttons at the right end.
                    let room = (ui.available_width() - 168.0).max(120.0);
                    ui.allocate_ui(Vec2::new(room, 24.0), |ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(msg)
                                    .size(11.0)
                                    .color(theme::text_secondary()),
                            )
                            .wrap(),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if close_icon_button(ui)
                            .on_hover_text("Dismiss setup reminder")
                            .clicked()
                        {
                            modern.setup_banner_dismissed = true;
                        }
                        if ui
                            .add_sized(
                                [118.0, tokens::BUTTON_HEIGHT],
                                egui::Button::new(
                                    egui::RichText::new("Open Quick Setup")
                                        .size(10.5)
                                        .strong()
                                        .color(crate::modern_ui::theme::ink()),
                                )
                                .fill(accent_piano())
                                .stroke(Stroke::NONE)
                                .corner_radius(crate::modern_ui::theme::corner(6)),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            modern.setup_wizard_open = true;
                        }
                    });
                },
            );
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loaded_setup_shows_no_banner() {
        let ctx = egui::Context::default();
        let mut modern = ModernUiState::new(true);
        modern.setup_wizard_open = false;
        let out = ctx.run(Default::default(), |ctx| {
            render_setup_banner(ctx, &mut modern, true, true)
        });
        assert!(out
            .shapes
            .iter()
            .all(|s| !matches!(s.shape, egui::Shape::Text(_))));
    }
}
