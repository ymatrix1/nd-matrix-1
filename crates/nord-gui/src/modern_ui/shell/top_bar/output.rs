//! Right end of the top bar: panic, settings, theme, setup, level meter, Master knob.

use crate::audio::{AudioCommand, AudioHandle};
use crate::modern_ui::meter;
use crate::modern_ui::shell::program::panic;
use crate::modern_ui::theme::tokens;
use crate::modern_ui::theme::{self, accent_fx, accent_organ, accent_warn};
use crate::modern_ui::widgets::{self, *};
use crate::modern_ui::ModernUiState;
use crate::panel::Stage4PanelState;
use egui::{Color32, Stroke, Ui, Vec2};

/// Laid out right to left.
pub(super) fn output_group(
    ui: &mut Ui,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    all_ready: bool,
    now: f64,
    with_meter: bool,
) {
    if ui
        .add(
            egui::Button::new(egui::RichText::new("!").strong().color(accent_warn()))
                .min_size(Vec2::new(24.0, 24.0)),
        )
        .on_hover_text("All Notes Off (MIDI Panic)")
        .clicked()
    {
        panic(state, audio);
        modern.show_toast("All Notes Off (Panic)", now);
    }
    if gear_button(ui, modern.settings_open)
        .on_hover_text("Settings & Engine Menus")
        .clicked()
    {
        modern.settings_open = !modern.settings_open;
    }
    // Sun / Moon Dark <-> Light Theme Icon Toggle (24x24, right next to Settings gear)
    if widgets::theme_toggle_button(ui, modern.light_mode).clicked() {
        modern.set_theme_choice(Some(!modern.light_mode));
        theme::apply_modern_visuals_mode(ui.ctx(), modern.light_mode);
    }
    let (setup_lbl, setup_col) = if all_ready {
        ("Ready", accent_fx())
    } else {
        ("Setup", accent_organ())
    };
    if ui
        .add_sized(
            [56.0, 24.0],
            egui::Button::new(
                egui::RichText::new(setup_lbl)
                    .size(10.5)
                    .strong()
                    .color(setup_col),
            )
            .fill(theme::bg_surface_2())
            .stroke(Stroke::new(1.0_f32, setup_col))
            .corner_radius(crate::modern_ui::theme::corner(6)),
        )
        .on_hover_text("Open Guided Quick Setup (Firmware, Sound Library & Audio)")
        .clicked()
    {
        modern.setup_wizard_open = true;
    }
    if with_meter {
        meter_bars(ui, audio);
    }
    if arc_knob(
        ui,
        "",
        &mut state.master_volume,
        0.0,
        1.0,
        0.85,
        "%",
        theme::text_primary(),
        // the box of an unlabelled knob is 4 wider than the knob: one bar high
        tokens::BAR_HEIGHT - 4.0,
        false,
    ) {
        audio.send_command(AudioCommand::SetMasterVolume(state.master_volume));
    }
}

/// Stereo peak meter of the master bus.
fn meter_bars(ui: &mut Ui, audio: &AudioHandle) {
    let (m_rect, _) = ui.allocate_exact_size(Vec2::new(50.0, 15.0), egui::Sense::hover());
    {
        // Live ballistic peak meter driven by instantaneous per-block audio peak
        let raw_peak = audio.meter().live_peak().clamp(0.0, 1.0);
        let cur = meter::level(ui.ctx(), raw_peak);

        let meter_color = |t: f32| -> Color32 {
            let t = t.clamp(0.0, 1.0);
            let lerp = |a: (f32, f32, f32), b: (f32, f32, f32), u: f32| -> Color32 {
                Color32::from_rgb(
                    (a.0 + (b.0 - a.0) * u).round() as u8,
                    (a.1 + (b.1 - a.1) * u).round() as u8,
                    (a.2 + (b.2 - a.2) * u).round() as u8,
                )
            };
            let green = (16.0, 185.0, 129.0);
            let amber = (245.0, 158.0, 11.0);
            let coral = (251.0, 113.0, 133.0);
            if t < 0.65 {
                lerp(green, (110.0, 210.0, 110.0), t / 0.65)
            } else if t < 0.85 {
                lerp((110.0, 210.0, 110.0), amber, (t - 0.65) / 0.20)
            } else {
                lerp(amber, coral, (t - 0.85) / 0.15)
            }
        };

        let p = ui.painter();
        let lvls = [cur, (cur * 0.93).clamp(0.0, 1.0)];
        for (row, lvl) in [(1.0_f32, lvls[0]), (8.5_f32, lvls[1])] {
            let bar = egui::Rect::from_min_size(
                m_rect.min + Vec2::new(0.0, row),
                Vec2::new(m_rect.width(), 5.5),
            );
            p.rect(
                bar,
                crate::modern_ui::theme::corner(3),
                theme::bg_inset(),
                Stroke::new(1.0_f32, theme::border_subtle()),
                egui::StrokeKind::Inside,
            );
            let inner = bar.shrink(1.0);
            let fill_w = inner.width() * lvl;
            if fill_w >= 1.5 {
                // Single unified GPU vertex-colored capsule mesh (smooth gradient, zero banding, rounded ends)
                let r = (inner.height() * 0.5).min(fill_w * 0.5);
                let x_left = inner.left();
                let x_right = inner.left() + fill_w;
                let cy = inner.center().y;
                let mut cols: Vec<(f32, f32)> = Vec::with_capacity(14);
                const CAP_STEPS: usize = 4;
                for k in 0..=CAP_STEPS {
                    let a = std::f32::consts::PI * 0.5 * (k as f32 / CAP_STEPS as f32);
                    let x = x_left + r * (1.0 - a.cos());
                    let half_h = r * a.sin();
                    cols.push((x, half_h));
                }
                // Mid gradient stop pins at 65% and 85% of full track width so colors interpolate smoothly
                for stop in [0.65_f32, 0.85_f32] {
                    let sx = inner.left() + inner.width() * stop;
                    if sx > x_left + r + 0.2 && sx < x_right - r - 0.2 {
                        cols.push((sx, r));
                    }
                }
                for k in 0..=CAP_STEPS {
                    let a = std::f32::consts::PI * 0.5 * (1.0 - (k as f32 / CAP_STEPS as f32));
                    let x = x_right - r * (1.0 - a.cos());
                    let half_h = r * a.sin();
                    cols.push((x, half_h));
                }
                let mut mesh = egui::Mesh::default();
                for &(x, half_h) in &cols {
                    let t = ((x - inner.left()) / inner.width().max(1e-4)).clamp(0.0, 1.0);
                    let col = meter_color(t);
                    mesh.colored_vertex(egui::Pos2::new(x, cy - half_h), col);
                    mesh.colored_vertex(egui::Pos2::new(x, cy + half_h), col);
                }
                for i in 0..(cols.len() - 1) {
                    let base = (i * 2) as u32;
                    mesh.add_triangle(base, base + 2, base + 3);
                    mesh.add_triangle(base, base + 3, base + 1);
                }
                p.add(egui::Shape::mesh(mesh));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(draw: impl FnOnce(&mut Ui)) -> Vec<String> {
        let ctx = egui::Context::default();
        let mut draw = Some(draw);
        let out = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                if let Some(draw) = draw.take() {
                    draw(ui);
                }
            });
        });
        out.shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_setup_button_says_when_everything_is_loaded() {
        let (audio, _rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        for (ready, label) in [(true, "Ready"), (false, "Setup")] {
            let seen =
                texts(|ui| output_group(ui, &mut state, &mut modern, &audio, ready, 0.0, true));
            assert!(seen.iter().any(|t| t == label), "{label}");
        }
    }
}
