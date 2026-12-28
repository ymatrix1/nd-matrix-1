//! The pedal diagram of the Pedal menu: one bar each for the Left, Middle and Right pedal that
//! fills as the pedal goes down (manual OS v1.6x p.60), read from the engine telemetry.

use crate::modern_ui::theme::{accent_piano, text_muted};
use egui::{Sense, Stroke, Ui, Vec2};
use nord_core::engine::Telemetry;

/// ASSUMED drawing size in points; the hardware OLED layout is not reproduced.
const BAR: Vec2 = Vec2::new(14.0, 42.0);
/// ASSUMED: width of one bar with its name, so the longest name fits, and the gap between two.
const COLUMN: f32 = 32.0;
const GAP: f32 = 8.0;

/// Bar fill `0..=1` of `[left, middle, right]`; all up before the engine published anything.
fn fills(telemetry: Option<&Telemetry>) -> [f32; 3] {
    telemetry.map_or([0.0; 3], |t| {
        t.pedals.map(|p| f32::from(p) / f32::from(u8::MAX))
    })
}

/// The Left and Mid rows of the TP-1 read `Sustain Only` while a TP-2 is attached too (manual
/// p.26). Draws the text and returns `true` for those rows.
pub(super) fn sustain_only(ui: &mut Ui, item_id: &str, telemetry: Option<&Telemetry>) -> bool {
    let dead = telemetry.is_some_and(|t| t.tp1_sustain_only)
        && matches!(item_id, "pedal.3.left" | "pedal.3.middle");
    if dead {
        ui.label(
            egui::RichText::new("Sustain Only")
                .size(10.0)
                .color(text_muted()),
        );
    }
    dead
}

pub(super) fn show(ui: &mut Ui, telemetry: Option<&Telemetry>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        for (name, fill) in ["Left", "Mid", "Right"].into_iter().zip(fills(telemetry)) {
            let column = Vec2::new(COLUMN, BAR.y + 18.0);
            let below = egui::Layout::top_down(egui::Align::Center);
            ui.allocate_ui_with_layout(column, below, |ui| {
                let (rect, _) = ui.allocate_exact_size(BAR, Sense::hover());
                let painter = ui.painter();
                let mut full = rect;
                full.min.y = rect.max.y - rect.height() * fill;
                painter.rect_filled(full, crate::modern_ui::theme::corner(2), accent_piano());
                painter.rect_stroke(
                    rect,
                    crate::modern_ui::theme::corner(2),
                    Stroke::new(1.0_f32, text_muted()),
                    egui::StrokeKind::Inside,
                );
                ui.label(egui::RichText::new(name).size(9.0).color(text_muted()));
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_dead_tp1_rows_read_sustain_only() {
        let ctx = egui::Context::default();
        let dead = Telemetry {
            tp1_sustain_only: true,
            ..Telemetry::default()
        };
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                assert!(sustain_only(ui, "pedal.3.left", Some(&dead)));
                assert!(sustain_only(ui, "pedal.3.middle", Some(&dead)));
                assert!(!sustain_only(ui, "pedal.3.right", Some(&dead)));
                assert!(!sustain_only(ui, "pedal.4.left", Some(&dead)));
                assert!(!sustain_only(
                    ui,
                    "pedal.3.left",
                    Some(&Telemetry::default())
                ));
                assert!(!sustain_only(ui, "pedal.3.left", None));
            });
        });
    }

    #[test]
    fn bars_follow_the_pedal_positions() {
        assert_eq!(fills(None), [0.0; 3]);
        let t = Telemetry {
            pedals: [255, 0, 128],
            ..Telemetry::default()
        };
        let [left, middle, right] = fills(Some(&t));
        assert_eq!((left, middle), (1.0, 0.0));
        assert!((right - 0.5).abs() < 0.01);
    }

    #[test]
    fn it_draws_without_a_running_engine() {
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| show(ui, None));
        });
    }

    #[test]
    fn each_name_is_under_its_own_bar() {
        let ctx = egui::Context::default();
        let out = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| show(ui, None));
        });
        let names: Vec<egui::Rect> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.visual_bounding_rect()),
                _ => None,
            })
            .collect();
        let bars: Vec<egui::Rect> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(r) if r.rect.size() == BAR => Some(r.rect),
                _ => None,
            })
            .collect();
        assert_eq!((names.len(), bars.len()), (3, 3));
        for (name, bar) in names.iter().zip(&bars) {
            assert!(
                (name.center().x - bar.center().x).abs() < 1.0,
                "{name:?} {bar:?}"
            );
        }
        for pair in names.windows(2) {
            assert!(pair[1].left() - pair[0].right() >= 4.0, "{pair:?}");
        }
    }
}
