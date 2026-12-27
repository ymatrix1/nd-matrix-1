//! The Rotary row of the Organ bay (manual p.53): speed, STOP MODE, stop ANGLE, ORGAN routing,
//! CLOSE MIC, mic ANGLE and DRIVE. The speaker is shared, so every edit reaches both layers.

use crate::audio::{AudioCommand, AudioHandle, OrganEdit};
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::theme::{ACCENT_ORGAN, TEXT_MUTED};
use crate::modern_ui::widgets::{arc_knob, chip_button, modern_select};
use crate::panel::Stage4PanelState;
use egui::Ui;
use nord_core::organ::{RotarySpeed, STOP_ANGLE_LABELS};

fn organ(audio: &AudioHandle, edit: OrganEdit) {
    audio.send_command(AudioCommand::Organ(edit));
}

/// SLOW/STOP, FAST and STOP MODE. STOP MODE makes the slow position the brake and stays on while
/// the speed changes.
fn speed_chips(
    ui: &mut Ui,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
) {
    let fast = state.rotary_speed == RotarySpeed::Fast;
    let slow_label = if state.rotary_stop { "Stop" } else { "Slow" };
    let mut edit = None;
    if chip_button(ui, slow_label, !fast, ACCENT_ORGAN).clicked() {
        edit = Some((false, state.rotary_stop));
    }
    if chip_button(ui, "Fast", fast, ACCENT_ORGAN).clicked() {
        edit = Some((true, state.rotary_stop));
    }
    if chip_button(ui, "Stop Mode", state.rotary_stop, ACCENT_ORGAN)
        .on_hover_text("The slow position stops the rotors")
        .clicked()
    {
        edit = Some((fast, !state.rotary_stop));
    }
    if let Some((fast, stop_mode)) = edit {
        state.rotary_speed = if fast {
            RotarySpeed::Fast
        } else {
            RotarySpeed::Slow
        };
        state.rotary_stop = stop_mode;
        organ(audio, OrganEdit::Rotary { fast, stop_mode });
        modern.dirty = true;
    }
}

/// Diameter of the Drive knob; its box (`diameter + 30`) sets the height of the row.
const DRIVE_DIAMETER: f32 = 24.0;

/// Draws the row.
pub(super) fn rotary_row(
    ui: &mut Ui,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
) {
    let morph = modern.morph_assign_source.is_some();
    ui.horizontal(|ui| {
        // The knob is the tallest item; without this the label sits at the top of the row.
        ui.set_min_height(DRIVE_DIAMETER + 24.0);
        ui.label(
            egui::RichText::new("ROTARY")
                .size(8.5)
                .strong()
                .color(TEXT_MUTED),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if arc_knob(
                ui,
                "Drive",
                &mut state.rotary_drive,
                0.0,
                1.0,
                0.25,
                "%",
                ACCENT_ORGAN,
                DRIVE_DIAMETER,
                morph,
            ) {
                audio.send_command(AudioCommand::SetRotaryDrive(state.rotary_drive));
                modern.dirty = true;
            }
            let chips = egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true);
            ui.with_layout(chips, |ui| {
                // tight, so the row stays one line in the plugin's default window
                ui.spacing_mut().item_spacing.x = 4.0;
                speed_chips(ui, state, modern, audio);
                let mut angle = state.organ_ui.rotary_stop_angle;
                let options: [(&str, u8); 7] =
                    std::array::from_fn(|i| (STOP_ANGLE_LABELS[i], i as u8));
                if modern_select(
                    ui,
                    "rotary_stop_angle",
                    &mut angle,
                    &options,
                    96.0,
                    ACCENT_ORGAN,
                ) {
                    state.organ_ui.rotary_stop_angle = angle;
                    organ(audio, OrganEdit::RotaryStopAngle(angle));
                    modern.dirty = true;
                }
                if chip_button(ui, "Organ", state.organ_ui.rotary_organ, ACCENT_ORGAN)
                    .on_hover_text("Route the Organ through the rotary speaker")
                    .clicked()
                {
                    state.organ_ui.rotary_organ = !state.organ_ui.rotary_organ;
                    organ(audio, OrganEdit::RotaryOrgan(state.organ_ui.rotary_organ));
                    modern.dirty = true;
                }
                if chip_button(ui, "Close", state.organ_ui.close_mic, ACCENT_ORGAN).clicked() {
                    state.organ_ui.close_mic = !state.organ_ui.close_mic;
                    organ(audio, OrganEdit::CloseMic(state.organ_ui.close_mic));
                    modern.dirty = true;
                }
                let wide = state.organ_ui.rotary_angle_wide;
                let mic = if wide { "Mic Wide" } else { "Mic Narrow" };
                if chip_button(ui, mic, !wide, ACCENT_ORGAN)
                    .on_hover_text("Rotary microphone angle")
                    .clicked()
                {
                    state.organ_ui.rotary_angle_wide = !wide;
                    organ(audio, OrganEdit::RotaryAngle { wide: !wide });
                    modern.dirty = true;
                }
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_row_renders_and_sends_nothing_untouched() {
        let ctx = egui::Context::default();
        let (audio, rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                rotary_row(ui, &mut state, &mut modern, &audio);
            });
        });
        assert!(rx.try_recv().is_err());
    }
}
