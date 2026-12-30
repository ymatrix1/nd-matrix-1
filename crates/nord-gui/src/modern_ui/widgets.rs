//! The call signatures the bays use, over [`super::components`]: each function builds the props
//! from `&mut` state and writes the component's event back.

use super::components::{self as c};
use egui::{Color32, Response, Ui};

pub use super::components::{name_button, name_slider};

pub fn m1_badge(ui: &mut Ui, size: f32) {
    c::BrandBadge { size }.show(ui);
}

pub fn music_note_badge(ui: &mut Ui, accent: Color32) {
    c::NoteBadge { accent }.show(ui);
}

/// Flips `on` when clicked; `Response::clicked` tells the caller.
pub fn power_button(ui: &mut Ui, on: &mut bool, accent: Color32) -> Response {
    let shown = c::PowerButton {
        on: *on,
        accent,
        id: None,
    }
    .show(ui);
    *on = shown.event.unwrap_or(*on);
    shown.response
}

/// [`power_button`] for one layer column.
pub fn mini_power_button(ui: &mut Ui, on: &mut bool, accent: Color32) -> Response {
    let shown = c::LayerPower {
        on: *on,
        accent,
        id: None,
    }
    .show(ui);
    *on = shown.event.unwrap_or(*on);
    shown.response
}

pub fn led_dot(ui: &mut Ui, on: bool, accent: Color32) {
    c::LedDot { on, accent }.show(ui);
}

pub fn star_button(ui: &mut Ui, active: bool) -> Response {
    c::StarButton { active, id: None }.show(ui).response
}

pub fn close_icon_button(ui: &mut Ui) -> Response {
    c::CloseButton { id: None }.show(ui).response
}

pub fn gear_button(ui: &mut Ui, active: bool) -> Response {
    c::GearButton { active, id: None }.show(ui).response
}

pub fn step_arrow_button(ui: &mut Ui, right: bool) -> Response {
    c::StepButton { right, id: None }.show(ui).response
}

pub fn undo_icon_button(ui: &mut Ui) -> Response {
    c::UndoButton { id: None }.show(ui).response
}

pub fn theme_toggle_button(ui: &mut Ui, light_mode: bool) -> Response {
    c::ThemeButton {
        light_mode,
        id: None,
    }
    .show(ui)
    .response
}

pub fn morph_capsule_pill(
    ui: &mut Ui,
    label: &str,
    active: bool,
    assigning: bool,
    level: f32,
) -> Response {
    c::MorphPill {
        label,
        active,
        assigning,
        level,
        id: None,
    }
    .show(ui)
    .response
}

pub fn modern_select<T: PartialEq + Copy>(
    ui: &mut Ui,
    id: &str,
    current: &mut T,
    options: &[(&str, T)],
    width: f32,
    accent: Color32,
) -> bool {
    let picked = c::Select {
        salt: id,
        value: *current,
        options,
        width,
        accent,
        id: None,
    }
    .show(ui)
    .event;
    write_back(current, picked)
}

pub fn chip_button(ui: &mut Ui, label: &str, active: bool, accent: Color32) -> Response {
    c::Chip {
        label,
        active,
        accent,
        id: None,
    }
    .show(ui)
    .response
}

/// The title row of a dialog: the title and the X at the right end share one centre line.
/// Returns whether the X was clicked.
pub fn dialog_header(ui: &mut Ui, title: &str) -> bool {
    let row = egui::vec2(
        ui.available_width(),
        crate::modern_ui::theme::tokens::ICON_BUTTON,
    );
    let centred = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(row, centred, |ui| {
        let size = crate::modern_ui::theme::tokens::F_DIALOG_TITLE;
        ui.label(egui::RichText::new(title).size(size).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            close_icon_button(ui).clicked()
        })
        .inner
    })
    .inner
}

pub fn gradient_primary_button(ui: &mut Ui, label: &str, width: f32, height: f32) -> Response {
    c::PrimaryButton {
        label,
        width,
        height,
        id: None,
    }
    .show(ui)
    .response
}

#[allow(clippy::too_many_arguments)]
pub fn arc_knob(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    min: f32,
    max: f32,
    default: f32,
    unit: &str,
    accent: Color32,
    diameter: f32,
    morph_highlight: bool,
) -> bool {
    arc_knob_shown(
        ui,
        label,
        value,
        (min, max, default),
        (unit, None),
        accent,
        diameter,
        morph_highlight,
    )
}

/// [`arc_knob`] with the readout given by the caller (`shown`), for knobs whose position is a
/// step of a table and not the value it stands for.
#[allow(clippy::too_many_arguments)]
pub fn arc_knob_shown(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    (min, max, default): (f32, f32, f32),
    (unit, shown): (&str, Option<&str>),
    accent: Color32,
    diameter: f32,
    morph_highlight: bool,
) -> bool {
    let edited = c::Knob {
        label,
        value: *value,
        min,
        max,
        default,
        unit,
        accent,
        diameter,
        morph_highlight,
        shown,
        id: None,
    }
    .show(ui)
    .event;
    write_back(value, edited)
}

pub fn vertical_fader(ui: &mut Ui, value: &mut f32, accent: Color32, height: f32) -> bool {
    let edited = c::Fader {
        value: *value,
        accent,
        height,
        id: None,
    }
    .show(ui)
    .event;
    write_back(value, edited)
}

pub fn drawbar_slider(
    ui: &mut Ui,
    value: &mut u8,
    footage: &str,
    is_white: bool,
    height: f32,
    leds: u8,
) -> bool {
    let edited = c::Drawbar {
        value: *value,
        footage,
        is_white,
        height,
        leds,
        id: None,
    }
    .show(ui)
    .event;
    write_back(value, edited)
}

pub fn synth_scope(ui: &mut Ui, cutoff: f32, resonance: f32, shape: f32, title: &str) {
    c::Scope {
        cutoff,
        resonance,
        shape,
        title,
    }
    .show(ui);
}

/// Stores an edit event; returns whether there was one.
fn write_back<T>(value: &mut T, event: Option<T>) -> bool {
    let changed = event.is_some();
    if let Some(next) = event {
        *value = next;
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modern_ui::theme::{accent_organ, accent_piano, accent_synth};

    #[test]
    fn widgets_render_cleanly_in_headless_egui() {
        let ctx = egui::Context::default();
        let mut on = true;
        let mut knob = 0.5_f32;
        let mut fader = 0.7_f32;
        let mut db = 6_u8;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                m1_badge(ui, 24.0);
                power_button(ui, &mut on, accent_organ());
                chip_button(ui, "B3", true, accent_organ());
                arc_knob(
                    ui,
                    "Cutoff",
                    &mut knob,
                    0.0,
                    1.0,
                    0.5,
                    "%",
                    accent_synth(),
                    30.0,
                    true,
                );
                vertical_fader(ui, &mut fader, accent_piano(), 70.0);
                drawbar_slider(ui, &mut db, "8'", true, 70.0, 3);
                synth_scope(ui, 0.6, 0.25, 0.5, "ANALOG");
            });
        });
        assert!(on);
        assert_eq!(db, 6);
    }

    #[test]
    fn an_event_is_written_back_and_reported() {
        let mut v = 1;
        assert!(!write_back(&mut v, None));
        assert!(write_back(&mut v, Some(2)));
        assert_eq!(v, 2);
    }
}
