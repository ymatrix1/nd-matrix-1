//! An envelope time knob: the instrument's 128 positions and their displayed times (manual p.33).

use crate::modern_ui::synth_filter::{knob_label, knob_secs, SynthFilter};
use crate::modern_ui::theme::accent_synth;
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
        accent_synth(),
        25.0,
        false,
    );
    if moved {
        *knob = at.round().clamp(0.0, 127.0) as u8;
    }
    moved
}

/// [`time_knob_position`] for a time kept in seconds: it shows the nearest position and takes the
/// position's time only when turned. The tables repeat some times and the nearest position is the
/// first of a pair, so an upward turn steps on to the next time: a slow drag would stop there.
pub(super) fn time_knob(ui: &mut Ui, label: &str, stage: usize, secs: &mut f32) -> bool {
    let start = SynthFilter::knob_for_secs(stage, *secs);
    let mut knob = start;
    let moved = time_knob_position(ui, label, stage, &mut knob);
    if moved {
        while knob > start && knob < 127 && knob_secs(stage, knob) == knob_secs(stage, start) {
            knob += 1;
        }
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

    /// Drags the attack knob up by one point a frame, about one position, for `frames` frames.
    fn drag_up_slowly(secs: &mut f32, frames: u8) {
        let ctx = egui::Context::default();
        ctx.style_mut(|s| s.interaction.tooltip_delay = f32::MAX);
        let start = egui::pos2(25.0, 112.0);
        let button = egui::Event::PointerButton {
            pos: start,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        };
        // Lay out, press, hold long enough to be a drag, then move.
        let mut events = vec![
            vec![],
            vec![egui::Event::PointerMoved(start), button],
            vec![],
        ];
        events.extend((1..=frames).map(|n| {
            let to = start - egui::vec2(0.0, f32::from(n));
            vec![egui::Event::PointerMoved(to)]
        }));
        for (i, events) in events.into_iter().enumerate() {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(300.0, 200.0),
                )),
                time: Some(i as f64),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        ui.add_space(100.0);
                        time_knob(ui, "A", 0, secs);
                    });
            });
        }
    }

    #[test]
    fn a_slow_drag_up_crosses_a_repeated_time() {
        // attack positions 101 and 102 show the same time
        assert_eq!(knob_secs(0, 101), knob_secs(0, 102));
        let mut secs = knob_secs(0, 101);
        drag_up_slowly(&mut secs, 8);
        assert!(secs > knob_secs(0, 103), "stopped at {secs} s");
    }
}
