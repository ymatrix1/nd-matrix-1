//! The 4 color-coded engine bays of the ND Matrix 1 Modern VST UI:
//! Organ (Amber), Piano (Sky), Synth (Violet with 3 sub-tabs), and Effects (Emerald).

mod effects;
mod effects_units;
pub(super) mod header;
pub mod layer_clipboard;
mod layer_controls;
mod layer_fader;
mod organ;
mod organ_bars;
mod organ_leds;
mod organ_rotary;
mod piano;
mod piano_missing;
mod rows;
mod synth;

pub use effects::render_effects_bay;
use layer_controls::{init_chip, layer_controls};
pub use organ::render_organ_bay;
pub use piano::render_piano_bay;
pub(super) use rows::equal_row;
pub use synth::render_synth_bay;

use super::components::{
    LayerButton, OctaveStepper, Panel, PedalFlags, SectionCard, SoundField, SpacedRow, ZoneButtons,
};
use egui::{Color32, Ui};

pub(super) fn bay_card(ui: &mut Ui, accent: Color32, add_contents: impl FnOnce(&mut Ui)) {
    SectionCard { accent }.show(ui, add_contents);
}

pub(super) fn sub_panel(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    Panel.show(ui, add_contents);
}

/// Crisp HTML-matched square-ish chip button (`A`, `B`, `C`), lit when `active`.
pub(super) fn layer_button(
    ui: &mut Ui,
    label: &str,
    active: bool,
    accent: Color32,
) -> egui::Response {
    LayerButton {
        label,
        active,
        accent,
        id: None,
    }
    .show(ui)
    .response
}

/// Distributes `count` knobs evenly across the full card width.
pub(super) fn spaced_knob_row(
    ui: &mut Ui,
    count: usize,
    knob_box_w: f32,
    body: impl FnOnce(&mut Ui),
) {
    SpacedRow {
        count,
        box_width: knob_box_w,
    }
    .show(ui, body);
}

/// HTML-matched sound selector pill (the chips are laid out first by `header::sound_header`).
pub(super) fn sound_pill_button(
    ui: &mut Ui,
    label: &str,
    accent: Color32,
    w: f32,
) -> (bool, egui::Rect) {
    let shown = SoundField {
        label,
        accent,
        width: w,
        id: None,
    }
    .show(ui);
    (shown.event.is_some(), shown.response.rect)
}

#[allow(clippy::too_many_arguments)] // one strip, each argument is a distinct control state
pub(super) fn zone_and_flags_strip(
    ui: &mut Ui,
    accent: Color32,
    octave: &mut i8,
    sustped: &mut bool,
    pstick: &mut bool,
    aux: &mut bool,
    zones: &mut u8,
    split_on: bool,
) -> (bool, bool) {
    let mut flags_changed = false;
    // The zone LEDs are dark without a split (`kb_zone::shown`, manual p.39) and a click keeps
    // the set one the firmware can store.
    let lit = crate::panel::kb_zone::shown(crate::panel::kb_zone::lits_of(*zones), split_on);
    let zone = ZoneButtons {
        lit,
        accent,
        split_on,
        id: None,
    }
    .show(ui);
    if let Some(z) = zone {
        *zones = super::zones::toggle_zone(*zones, z);
        flags_changed = true;
    }
    let flag = PedalFlags {
        on: [*sustped, *pstick, *aux],
        accent,
        id: None,
    }
    .show(ui);
    if let Some(i) = flag {
        let flag = [sustped, pstick, aux].into_iter().nth(i);
        if let Some(flag) = flag {
            *flag = !*flag;
            flags_changed = true;
        }
    }
    let step = OctaveStepper {
        value: *octave,
        id: None,
    }
    .show(ui);
    if let Some(next) = step {
        *octave = next;
    }
    (step.is_some(), flags_changed)
}

/// SOLO click on `section`: turns the other sections' layers off (or back on) and tells the engine
/// every layer's ON state (manual p.18, p.23, p.27).
pub(super) fn apply_solo(
    state: &mut crate::panel::Stage4PanelState,
    audio: &crate::audio::AudioHandle,
    section: super::zones::Section,
) {
    let cur = [
        state.organ_a_active,
        state.organ_b_active,
        state.piano_a_active,
        state.piano_b_active,
        state.synth_a_active,
        state.synth_b_active,
        state.synth_c_active,
    ];
    let solo_on = !super::layer_ops::is_solo(cur, section);
    let on = super::layer_ops::solo_flags(cur, section, solo_on);
    // STORE leaves the program's layer switches alone while SOLO is on.
    state.program_ui.solo = solo_on;
    [
        state.organ_a_active,
        state.organ_b_active,
        state.piano_a_active,
        state.piano_b_active,
        state.synth_a_active,
        state.synth_b_active,
        state.synth_c_active,
    ] = on;
    // SOLO sets every layer in both scenes.
    state.scene_other = super::program_mirror::layer_mask(state);
    for (i, flag) in on.into_iter().enumerate() {
        audio.send_command(crate::audio::AudioCommand::SetLayerActive(i, flag));
    }
}

#[cfg(test)]
mod effects_tests;
#[cfg(test)]
mod organ_tests;
#[cfg(test)]
mod overview_synth_tests;
#[cfg(test)]
mod overview_tests;
#[cfg(test)]
mod solo_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::AudioHandle;
    use crate::library::BackupLibraryState;
    use crate::modern_ui::state::ModernUiState;
    use crate::panel::Stage4PanelState;

    #[test]
    fn all_four_bays_render_without_panicking() {
        let ctx = egui::Context::default();
        let (audio, _rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let library = BackupLibraryState::new();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                render_organ_bay(ui, &mut state, &mut modern, &audio);
                render_piano_bay(ui, &mut state, &mut modern, &audio, &library);
                render_synth_bay(ui, &mut state, &mut modern, &audio);
                render_effects_bay(ui, &mut state, &mut modern, &audio);
            });
        });
    }
}
