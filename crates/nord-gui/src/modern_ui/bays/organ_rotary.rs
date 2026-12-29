//! The Rotary row of the Organ bay (manual p.53): speed, STOP MODE, stop ANGLE, ORGAN routing,
//! CLOSE MIC, mic ANGLE and DRIVE. The speaker is shared, so every edit reaches both layers.

use crate::audio::{AudioCommand, AudioHandle, OrganEdit};
use crate::modern_ui::components::Caption;
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::theme::{accent_organ, tokens};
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
    if chip_button(ui, slow_label, !fast, accent_organ()).clicked() {
        edit = Some((false, state.rotary_stop));
    }
    if chip_button(ui, "Fast", fast, accent_organ()).clicked() {
        edit = Some((true, state.rotary_stop));
    }
    if chip_button(ui, "Stop Mode", state.rotary_stop, accent_organ())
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
    // Two lines beside the caption: they fit the height of the Drive knob, and no label (a long
    // stop angle, "Mic Narrow") wraps in a usual window, which would push the lower bays down.
    ui.horizontal_top(|ui| {
        Caption { text: "ROTARY" }.show(ui);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            if arc_knob(
                ui,
                "Drive",
                &mut state.rotary_drive,
                0.0,
                1.0,
                0.25,
                "%",
                accent_organ(),
                DRIVE_DIAMETER,
                morph,
            ) {
                audio.send_command(AudioCommand::SetRotaryDrive(state.rotary_drive));
                modern.dirty = true;
            }
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                // the two lines end level with the knob's value readout
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                // Wrapped: in a narrow window the select goes to the next line, not under Drive.
                ui.horizontal_wrapped(|ui| {
                    // As high as the select, so the chips before it share its centre line.
                    ui.set_min_height(tokens::SELECT_HEIGHT);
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
                        accent_organ(),
                    ) {
                        state.organ_ui.rotary_stop_angle = angle;
                        organ(audio, OrganEdit::RotaryStopAngle(angle));
                        modern.dirty = true;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if chip_button(ui, "Organ", state.organ_ui.rotary_organ, accent_organ())
                        .on_hover_text("Route the Organ through the rotary speaker")
                        .clicked()
                    {
                        state.organ_ui.rotary_organ = !state.organ_ui.rotary_organ;
                        organ(audio, OrganEdit::RotaryOrgan(state.organ_ui.rotary_organ));
                        modern.dirty = true;
                    }
                    if chip_button(ui, "Close", state.organ_ui.close_mic, accent_organ()).clicked()
                    {
                        state.organ_ui.close_mic = !state.organ_ui.close_mic;
                        organ(audio, OrganEdit::CloseMic(state.organ_ui.close_mic));
                        modern.dirty = true;
                    }
                    let wide = state.organ_ui.rotary_angle_wide;
                    let mic = if wide { "Mic Wide" } else { "Mic Narrow" };
                    if chip_button(ui, mic, !wide, accent_organ())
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
