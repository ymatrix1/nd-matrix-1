//! The dialog a blocked STORE or Delete opens while Memory Protect is on (manual OS v1.6x p.57). It says
//! why and leads to the switch; it never turns the protection off itself.

use crate::modern_ui::state::{ModernUiState, SettingsTab};
use crate::modern_ui::theme::tokens;
use crate::modern_ui::widgets::close_icon_button;

/// Egui temporary memory key: `true` while the dialog is up.
const ID: &str = "modern_memory_protect_dialog";
pub(super) const TITLE: &str = "Memory Protect is on";
pub(super) const OPEN_SETTINGS: &str = "Open Settings > System";

/// Opens the dialog from the next [`show`].
pub(crate) fn request(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(ID), true));
}

fn requested(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(egui::Id::new(ID)).unwrap_or(false))
}

pub(super) fn dismiss(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<bool>(egui::Id::new(ID)));
}

pub(super) fn show(ctx: &egui::Context, modern: &mut ModernUiState) {
    if !requested(ctx) {
        return;
    }
    let mut close = false;
    let modal = egui::Modal::new(egui::Id::new(ID)).show(ctx, |ui| {
        ui.set_width(320.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(TITLE).size(12.5).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                close |= close_icon_button(ui).clicked();
            });
        });
        ui.separator();
        ui.label(
            "Nothing was changed. To save or delete, turn Memory Protect off in Settings, \
             System, then try again.",
        );
        ui.add_space(6.0);
        let settings =
            egui::Button::new(OPEN_SETTINGS).min_size(egui::Vec2::Y * tokens::BUTTON_HEIGHT);
        if ui.add(settings).clicked() {
            modern.save_modal_open = false;
            modern.browser_open = false;
            modern.settings_open = true;
            modern.settings_tab = SettingsTab::System;
            close = true;
        }
    });
    if close || modal.should_close() {
        dismiss(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dialog_stays_until_closed_and_escape_closes_it() {
        let ctx = egui::Context::default();
        let mut modern = ModernUiState::new(true);
        let mut frame = |events| {
            let raw = egui::RawInput {
                events,
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| show(ctx, &mut modern));
        };
        frame(vec![]);
        assert!(!requested(&ctx), "nothing opens by itself");
        request(&ctx);
        frame(vec![]);
        frame(vec![]);
        assert!(requested(&ctx));
        frame(vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }]);
        assert!(!requested(&ctx));
        assert!(!modern.settings_open);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_only_close_control_is_the_x_at_the_top_right() {
        use egui_kittest::{kittest::Queryable, Harness};

        let mut modern = ModernUiState::new(true);
        let mut harness = Harness::new(move |ctx| show(ctx, &mut modern));
        request(&harness.ctx);
        harness.run();
        let title = harness.get_by_label(TITLE).raw_bounds().expect("bounds");
        let switch = harness
            .get_by_label(OPEN_SETTINGS)
            .raw_bounds()
            .expect("bounds");
        // `get_by_label` panics on two, so this also says there is no second "Close".
        let close = harness.get_by_label("Close").raw_bounds().expect("bounds");
        assert!(close.x0 > title.x1, "{close:?} {title:?}");
        assert!(close.x1 >= switch.x1, "{close:?} {switch:?}");
        assert!(close.y1 <= switch.y0, "{close:?} {switch:?}");
        harness.get_by_label("Close").click();
        harness.run();
        assert!(!requested(&harness.ctx));
    }
}
