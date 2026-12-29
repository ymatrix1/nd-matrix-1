//! The list of loaded libraries, a block of its own inside the sound library card.

use crate::modern_ui::components::{module_card_frame, RemoveButton, RoleTag};
use crate::modern_ui::theme::{self, accent_fx, accent_piano, tokens};
use egui::{Align, Layout, Ui, Vec2};
use std::path::PathBuf;

/// The loaded libraries under their own heading, in a framed list. The first one is the primary.
pub(super) fn show(ui: &mut Ui, banks: &[PathBuf], summary: Option<&str>) -> Option<usize> {
    let mut remove = None;
    module_card_frame().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(
            egui::RichText::new(format!("Loaded libraries ({})", banks.len()))
                .size(tokens::F_TITLE)
                .strong()
                .color(theme::text_secondary()),
        );
        for (idx, path) in banks.iter().enumerate() {
            let fname = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("library");
            let (role, accent) = if idx == 0 {
                ("Primary", accent_fx())
            } else {
                ("Merged", accent_piano())
            };
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), tokens::BUTTON_HEIGHT),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    RoleTag { text: role, accent }.show(ui);
                    ui.label(
                        egui::RichText::new(fname)
                            .size(tokens::F_BODY)
                            .color(theme::text_primary()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let label = format!("Remove {fname}");
                        let button = RemoveButton { label: &label };
                        if button.show(ui).event.is_some() {
                            remove = Some(idx);
                        }
                    });
                },
            );
        }
        if let Some(summary) = summary {
            ui.label(
                egui::RichText::new(summary)
                    .size(tokens::F_LABEL)
                    .color(theme::text_secondary()),
            );
        }
    });
    remove
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block_height(count: usize) -> f32 {
        let banks: Vec<PathBuf> = (0..count).map(|i| format!("{i}.ns4b").into()).collect();
        let ctx = egui::Context::default();
        let mut height = 0.0;
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let block = ui.scope(|ui| assert_eq!(show(ui, &banks, Some("3 sounds")), None));
                height = block.response.rect.height();
            });
        });
        height
    }

    #[test]
    fn every_library_gets_a_row_inside_the_block() {
        let (one, three) = (block_height(1), block_height(3));
        assert_eq!(three - one, 2.0 * (24.0 + 6.0));
    }
}
