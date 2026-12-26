//! Piano and sample memory of the backup a save would write.

use super::text::megabytes;
use super::{ManagerApp, ERROR};
use crate::sounds;
use eframe::egui::{self, RichText};
use nord_core::cbin::{MemoryMeter, SoundKind};

/// Width of one memory bar.
const BAR_W: f32 = 420.0;

/// Text inside a meter: used of capacity, what a save adds and what is left or missing.
fn meter_text(m: &MemoryMeter) -> String {
    let name = match m.kind {
        SoundKind::Piano => "Piano",
        SoundKind::Sample => "Sample",
    };
    let gb = |b: u64| b as f64 / f64::from(1 << 30);
    let mut text = format!("{name} {:.2} of {:.0} GB", gb(m.total()), gb(m.capacity()));
    if m.added > 0 {
        text.push_str(&format!(" · +{}", megabytes(m.added)));
    }
    if m.over() > 0 {
        text.push_str(&format!(" · {} over", megabytes(m.over())));
    } else {
        text.push_str(&format!(" · {} free", megabytes(m.free())));
    }
    text
}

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
    fn a_meter_says_what_is_free_or_over() {
        let mut m = MemoryMeter::new(SoundKind::Piano);
        m.used = 1 << 30;
        assert_eq!(meter_text(&m), "Piano 1.00 of 2 GB · 1024.0 MB free");
        let mut s = MemoryMeter::new(SoundKind::Sample);
        s.used = 1 << 30;
        s.added = 1 << 20;
        assert_eq!(
            meter_text(&s),
            "Sample 1.00 of 1 GB · +1.0 MB · 1.0 MB over"
        );
    }
}
