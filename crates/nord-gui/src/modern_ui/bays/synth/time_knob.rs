//! An envelope time knob: the instrument's 128 positions and their displayed times (manual p.33).

use crate::modern_ui::synth_filter::{knob_label, knob_secs, SynthFilter};
use crate::modern_ui::theme::ACCENT_SYNTH;
use crate::modern_ui::widgets::arc_knob_shown;
use egui::Ui;

/// Knob of `stage` (0 attack, 1 decay, 2 release). Returns whether it moved.
pub(super) fn time_knob_position(ui: &mut Ui, label: &str, stage: usize, knob: &mut u8) -> bool {
    let shown = knob_label(stage, *knob);
    let mut at = f32::from(*knob);
    let moved = arc_knob_shown(
        ui,
        label,
        &mut at,
        (0.0, 127.0, 0.0),
        ("", Some(&shown)),
        ACCENT_SYNTH,
        25.0,
        false,
    );
    if moved {
        *knob = at.round().clamp(0.0, 127.0) as u8;
    }
    moved
}

/// [`time_knob_position`] for a time kept in seconds: it shows the nearest position and takes the
/// position's time only when turned.
pub(super) fn time_knob(ui: &mut Ui, label: &str, stage: usize, secs: &mut f32) -> bool {
    let mut knob = SynthFilter::knob_for_secs(stage, *secs);
    let moved = time_knob_position(ui, label, stage, &mut knob);
    if moved {
        *secs = knob_secs(stage, knob);
    }
    moved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_untouched_knob_keeps_a_time_between_two_positions() {
        let ctx = egui::Context::default();
        let mut secs = 0.3137;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                assert!(!time_knob(ui, "A", 0, &mut secs));
            });
        });
        assert_eq!(secs, 0.3137);
    }
}
