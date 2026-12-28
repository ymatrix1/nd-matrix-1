//! Oscillator and filter response display.

use crate::modern_ui::theme::{self, accent_synth, dim_accent, tokens};
use egui::{Align2, FontId, Pos2, Sense, Stroke, Ui, Vec2};
use std::f32::consts::PI;

/// Synth scope. Display only.
#[derive(Debug, Clone, Copy)]
pub struct Scope<'a> {
    pub cutoff: f32,
    pub resonance: f32,
    pub shape: f32,
    pub title: &'a str,
}

impl Scope<'_> {
    pub fn show(self, ui: &mut Ui) {
        let Scope {
            cutoff,
            resonance,
            shape,
            title,
        } = self;
        let w = ui.available_width().max(120.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, tokens::SCOPE_HEIGHT), Sense::hover());
        let p = ui.painter();
        let light = theme::is_light_mode();
        p.rect(
            rect,
            crate::modern_ui::theme::corner(tokens::R_CONTROL),
            theme::bg_inset(),
            Stroke::new(1.0_f32, theme::border_subtle()),
            egui::StrokeKind::Inside,
        );

        let cut = cutoff.clamp(0.0, 1.0);
        let res = resonance.clamp(0.0, 1.0);
        let shp = shape.clamp(0.0, 1.0);
        let n = 64;

        // Background oscillator waveform
        let osc_pts: Vec<Pos2> = (0..=n)
            .map(|i| {
                let u = i as f32 / n as f32;
                let t = u * PI * 6.0;
                let saw = 2.0 * (t / (2.0 * PI) - (0.5 + t / (2.0 * PI)).floor());
                let wave = saw * (0.4 + shp * 0.6) + t.sin() * (0.6 - shp * 0.4);
                Pos2::new(
                    rect.left() + 4.0 + u * (rect.width() - 8.0),
                    rect.center().y - wave * (rect.height() * 0.26),
                )
            })
            .collect();
        p.add(egui::Shape::line(
            osc_pts,
            Stroke::new(1.2_f32, dim_accent(accent_synth(), 110)),
        ));

        // Filter cutoff + resonance curve
        let cut_x = 0.14 + cut * 0.76;
        let flt_pts: Vec<Pos2> = (0..=n)
            .map(|i| {
                let u = i as f32 / n as f32;
                let nx = u / cut_x;
                let bump = (-((nx - 0.98) * 8.0).powi(2)).exp() * res * (rect.height() * 0.34);
                let y = if nx < 1.0 {
                    rect.top() + rect.height() * 0.48 - bump
                } else {
                    (rect.top() + rect.height() * 0.48 - bump
                        + (nx - 1.0).powf(1.35) * rect.height() * 1.1)
                        .min(rect.bottom() - 3.0)
                };
                Pos2::new(rect.left() + 4.0 + u * (rect.width() - 8.0), y)
            })
            .collect();
        let scope_txt = if light {
            theme::text_secondary()
        } else {
            dim_accent(theme::raw_text(), 180)
        };
        let flt_stroke_col = if light {
            tokens::SCOPE_LINE_LIGHT
        } else {
            theme::colors().scope_line
        };
        p.add(egui::Shape::line(
            flt_pts,
            Stroke::new(1.8_f32, flt_stroke_col),
        ));

        p.text(
            rect.left_top() + Vec2::new(6.0, 4.0),
            Align2::LEFT_TOP,
            title,
            FontId::monospace(tokens::F_TINY),
            scope_txt,
        );
        let hz = (80.0 * 200.0_f32.powf(cut)).round() as u32;
        let hz_txt = if hz >= 1000 {
            format!("{:.1} kHz", hz as f32 / 1000.0)
        } else {
            format!("{hz} Hz")
        };
        p.text(
            rect.right_top() + Vec2::new(-6.0, 4.0),
            Align2::RIGHT_TOP,
            format!("LP24 · {hz_txt} · RES {}%", (res * 100.0).round() as u32),
            FontId::monospace(tokens::F_TINY),
            scope_txt,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_readout_follows_the_filter() {
        let ctx = egui::Context::default();
        let out = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                Scope {
                    cutoff: 0.0,
                    resonance: 0.3,
                    shape: 0.5,
                    title: "Analog",
                }
                .show(ui);
            });
        });
        assert!(out.shapes.iter().any(
            |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == "LP24 · 80 Hz · RES 30%")
        ));
    }
}
