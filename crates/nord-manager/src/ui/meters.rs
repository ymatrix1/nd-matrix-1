//! Piano and sample memory of the backup a save would write.

use super::{ManagerApp, ERROR};
use crate::sounds;
use eframe::egui::{self, RichText};
use nord_core::cbin::sound_report::meter_text;

/// Width of one memory bar.
const BAR_W: f32 = 420.0;

impl ManagerApp {
    /// The two bars under the buttons, once a base backup is open.
    pub(super) fn memory_meters(&self, ui: &mut egui::Ui) {
        let Some(plan) = &self.plan else { return };
        let m = sounds::memory(plan, &self.libs, self.folder.as_ref());
        ui.horizontal_wrapped(|ui| {
            for meter in [m.piano, m.sample] {
                let over = meter.over() > 0;
                let text = RichText::new(meter_text(&meter))
                    .small()
                    .color(egui::Color32::WHITE);
                let fill = if over {
                    ERROR.gamma_multiply(0.6)
                } else {
                    egui::Color32::from_rgb(14, 116, 144)
                };
                ui.add(
                    egui::ProgressBar::new(meter.fraction().min(1.0))
                        .desired_width(BAR_W)
                        .fill(fill)
                        .text(text),
                )
                .on_hover_text(
                    "Every sound of the base backup plus the ones a save adds, by file size. \
                     1 GB = 1024 MB. The instrument's own count may differ slightly.",
                );
                if over {
                    ui.label(RichText::new("⚠ does not fit").small().color(ERROR));
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_meters_draw_without_a_backup() {
        let app = ManagerApp::new();
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| app.memory_meters(ui));
        });
    }
}
