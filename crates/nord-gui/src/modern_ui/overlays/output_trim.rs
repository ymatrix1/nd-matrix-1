//! Output tab card: the trim of outputs 1-2, the emulator's own gain control.
//!
//! The engine and the plugin already had the trim (`OutputRouting::trim_db`, `outx_trim_1..4`);
//! this card is its only panel control. 0 dB (the default) leaves every sample as it was.

use crate::audio::{AudioCommand, AudioHandle, ProgramEdit, SettingsEdit};
use crate::modern_ui::theme::{self, TEXT_MUTED};
use crate::modern_ui::ModernUiState;
use egui::Ui;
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

/// The value box and its reset. Sends only what the user changed.
pub(super) fn controls(ui: &mut Ui, modern: &mut ModernUiState, audio: &AudioHandle) {
    let before = modern.output_trim_db;
    ui.horizontal(|ui| {
        let name = ui.label("Trim (drag)");
        ui.add(
            egui::DragValue::new(&mut modern.output_trim_db)
                .range(-OUTPUT_TRIM_DB_RANGE..=OUTPUT_TRIM_DB_RANGE)
                .speed(0.1)
                .custom_formatter(|v, _| format!("{v:+.1} dB")),
        )
        .labelled_by(name.id);
        // Nothing to reset at the default.
        let changed = modern.output_trim_db != 0.0;
        if ui
            .add_enabled(changed, egui::Button::new("Reset"))
            .clicked()
        {
            modern.output_trim_db = 0.0;
        }
    });
    ui.label(
        egui::RichText::new("Outputs 1-2, after the master stage. 0 dB is the firmware level.")
            .size(10.0)
            .color(theme::text_primary()),
    );
    ui.label(
        egui::RichText::new("Above 0 dB the output limiter turns down the peaks that would clip.")
            .size(10.0)
            .color(TEXT_MUTED),
    );
    if modern.output_trim_db != before {
        send(modern.output_trim_db, audio);
    }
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
            egui::CentralPanel::default().show(ctx, |ui| controls(ui, &mut modern, &audio));
        });
        assert_eq!(modern.output_trim_db, 0.0);
        assert!(rx.try_recv().is_err());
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
