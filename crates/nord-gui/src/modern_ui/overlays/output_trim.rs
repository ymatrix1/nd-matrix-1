//! Output tab card: the trim of outputs 1-2, the emulator's own gain control.
//!
//! The engine and the plugin already had the trim (`OutputRouting::trim_db`, `outx_trim_1..4`);
//! this card is its only panel control. 0 dB (the default) leaves every sample as it was.

use super::settings::setting_row;
use crate::audio::{AudioCommand, AudioHandle, ProgramEdit, SettingsEdit};
use crate::modern_ui::theme::{self, text_muted};
use crate::modern_ui::ModernUiState;
use egui::{Rect, Ui};
use nord_core::engine::OUTPUT_TRIM_DB_RANGE;
use nord_panel::menus::Value;

/// Edit id of the trim. Not a menu item of the hardware, so it is not in the menus model.
pub const OUTPUT_TRIM_ID: &str = "emu.output_trim";

/// Sends `db` to the engine (standalone) or the host parameters (plugin).
fn send(db: f32, audio: &AudioHandle) {
    audio.send_command(AudioCommand::Program(ProgramEdit::Settings(SettingsEdit {
        id: OUTPUT_TRIM_ID,
        value: Value::Float(db),
    })));
}

/// Room between the value box and Reset.
///
/// ASSUMED: 8 pt, the spacing of the settings cards; the dialog's own default left them touching.
const GAP: f32 = 8.0;

/// The value box and its reset, on a settings row. Sends only what the user changed. Returns the
/// two rectangles (value, Reset).
pub(super) fn controls(
    ui: &mut Ui,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
) -> (Rect, Rect) {
    let before = modern.output_trim_db;
    let mut rects = (Rect::NOTHING, Rect::NOTHING);
    let mut boxed = None;
    let name = setting_row(ui, "Trim (drag)", |ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        // Right to left: Reset sits at the edge. Nothing to reset at the default.
        let changed = modern.output_trim_db != 0.0;
        let reset = ui.add_enabled(changed, egui::Button::new("Reset"));
        if reset.clicked() {
            modern.output_trim_db = 0.0;
        }
        let value = ui.add(
            egui::DragValue::new(&mut modern.output_trim_db)
                .range(-OUTPUT_TRIM_DB_RANGE..=OUTPUT_TRIM_DB_RANGE)
                .speed(0.1)
                .custom_formatter(|v, _| format!("{v:+.1} dB")),
        );
        rects = (value.rect, reset.rect);
        boxed = Some(value);
    });
    if let Some(value) = boxed {
        value.labelled_by(name);
    }
    ui.label(
        egui::RichText::new("Outputs 1-2, after the master stage. 0 dB is the firmware level.")
            .size(10.0)
            .color(theme::text_primary()),
    );
    ui.label(
        egui::RichText::new("Above 0 dB the output limiter turns down the peaks that would clip.")
            .size(10.0)
            .color(text_muted()),
    );
    if modern.output_trim_db != before {
        send(modern.output_trim_db, audio);
    }
    rects
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_untouched_card_sends_nothing_and_keeps_zero_db() {
        let ctx = egui::Context::default();
        let (audio, rx) = AudioHandle::new();
        let mut modern = ModernUiState::new(false);
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                controls(ui, &mut modern, &audio);
            });
        });
        assert_eq!(modern.output_trim_db, 0.0);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn reset_keeps_a_gap_from_the_value_box() {
        let ctx = egui::Context::default();
        let (audio, _rx) = AudioHandle::new();
        let mut modern = ModernUiState::new(false);
        modern.output_trim_db = 6.0;
        let mut rects = None;
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                rects = Some(controls(ui, &mut modern, &audio));
            });
        });
        let (value, reset) = rects.expect("drawn");
        assert!(
            reset.left() - value.right() >= GAP - 0.5,
            "{value:?} {reset:?}"
        );
    }

    #[test]
    fn the_value_reaches_the_queue_as_the_trim_edit() {
        let (audio, rx) = AudioHandle::new();
        send(3.5, &audio);
        let cmd = rx.try_recv().expect("sent");
        let AudioCommand::Program(ProgramEdit::Settings(e)) = cmd else {
            panic!("{cmd:?}");
        };
        assert_eq!((e.id, e.value), (OUTPUT_TRIM_ID, Value::Float(3.5)));
    }
}
