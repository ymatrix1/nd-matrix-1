//! The flashing TYPE LED of a Piano layer whose sound the library does not hold (manual p.24).

use egui::Ui;
use nord_core::piano::PianoCategory;

/// ASSUMED half period of the flash in seconds: the manual gives no rate. A frame of the
/// hardware LED would confirm it.
const HALF_PERIOD_S: f64 = 0.25;

/// Whether the LED (chip) of type `cat` is lit: the type of a missing piano flashes, the others
/// show the layer's type.
pub(super) fn type_led(
    ui: &Ui,
    missing: Option<PianoCategory>,
    cat: PianoCategory,
    shown: PianoCategory,
) -> bool {
    if missing != Some(cat) {
        return shown == cat;
    }
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_secs_f64(HALF_PERIOD_S));
    ui.input(|i| flash_phase(i.time))
}

fn flash_phase(time: f64) -> bool {
    (time / HALF_PERIOD_S).floor() as i64 % 2 == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit_at(time: f64, missing: Option<PianoCategory>, cat: PianoCategory) -> bool {
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            time: Some(time),
            ..Default::default()
        };
        let mut lit = false;
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                lit = type_led(ui, missing, cat, PianoCategory::Grand);
            });
        });
        lit
    }

    #[test]
    fn only_the_missing_type_flashes() {
        use PianoCategory::{Grand, Upright};
        for t in [0.1, 0.3, 0.6] {
            assert!(lit_at(t, None, Grand));
            assert!(!lit_at(t, None, Upright));
        }
        assert!(lit_at(0.1, Some(Grand), Grand));
        assert!(!lit_at(0.3, Some(Grand), Grand));
        assert!(lit_at(0.6, Some(Grand), Grand));
    }
}
