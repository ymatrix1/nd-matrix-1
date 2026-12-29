//! Master Clock pill, layout switcher and UI scale capsule.

use crate::audio::{AudioCommand, AudioHandle, ProgramEdit};
use crate::modern_ui::shell::program::tap_tempo;
use crate::modern_ui::theme::tokens;
use crate::modern_ui::theme::{self, accent_piano, text_muted};
use crate::modern_ui::{shortcuts, LayoutMode, ModernUiState};
use crate::panel::Stage4PanelState;
use egui::{Color32, Stroke, Ui};
use std::time::Duration;

/// How long after its last tempo the external clock still counts as running.
/// ASSUMED: `MidiClockFollower` reports every quarter beat, 0.5 s at 30 BPM, so 1 s spans a
/// missed report. A stopped clock on the hardware would give the real hold time.
const EXT_CLOCK_HOLD_S: f64 = 1.0;

impl ModernUiState {
    /// A tempo from the external MIDI clock at UI time `now`.
    pub(in crate::modern_ui) fn follow_external_tempo(&mut self, bpm: f32, now: f64) {
        self.bpm = bpm;
        self.ext_clock_at = Some(now);
    }

    /// The Master Clock is following an external MIDI clock at UI time `now`.
    fn external_clock(&self, now: f64) -> bool {
        self.follow_midi_clock
            && self
                .ext_clock_at
                .is_some_and(|at| now - at < EXT_CLOCK_HOLD_S)
    }
}

/// Content height of a framed bar group: with the 1 pt border it is as high as a bar button.
const GROUP_CONTENT: f32 = tokens::BAR_HEIGHT - 2.0;

pub(super) fn clock_group(
    ui: &mut Ui,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    now: f64,
) {
    // Grouped Master Clock Pill (uniform 24px height, centered items — matches HTML)
    egui::Frame::NONE
        .fill(theme::bg_inset())
        .stroke(Stroke::new(1.0_f32, theme::border_subtle()))
        .corner_radius(crate::modern_ui::theme::corner(6))
        .inner_margin(egui::Margin::symmetric(6, 0))
        .show(ui, |ui| {
            ui.set_height(GROUP_CONTENT);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.spacing_mut().button_padding.y = 0.0;
                // Same place and width as "CLK", so the bar does not move (manual p.40).
                if modern.external_clock(now) {
                    ui.label(
                        egui::RichText::new("EXT")
                            .size(9.0)
                            .strong()
                            .color(accent_piano()),
                    )
                    .on_hover_text("Following an external MIDI clock");
                    ui.ctx()
                        .request_repaint_after(Duration::from_secs_f64(EXT_CLOCK_HOLD_S));
                } else {
                    ui.label(
                        egui::RichText::new("CLK")
                            .size(9.0)
                            .strong()
                            .color(text_muted()),
                    );
                }
                if ui
                    .add(
                        egui::DragValue::new(&mut modern.bpm)
                            .range(30.0..=300.0)
                            .speed(0.5)
                            .fixed_decimals(1),
                    )
                    .on_hover_text("Master Clock BPM (drag to adjust)")
                    .changed()
                {
                    audio.send_command(AudioCommand::Program(ProgramEdit::MasterBpm(modern.bpm)));
                }
                for (lbl, active, tip, kind) in [
                    (
                        "TAP",
                        false,
                        "Tap Tempo: tap at least four times (manual p.40)",
                        0u8,
                    ),
                    ("PED", modern.pedal_tap, "Use Pedal for Tap Tempo", 2u8),
                ] {
                    let fill = if active {
                        theme::dim_accent(accent_piano(), 44)
                    } else {
                        theme::bg_surface_2()
                    };
                    let stroke = if active {
                        accent_piano()
                    } else {
                        theme::border_subtle()
                    };
                    let txt = if active {
                        theme::text_primary()
                    } else {
                        theme::text_secondary()
                    };
                    if ui
                        .add_sized(
                            [0.0, 18.0],
                            egui::Button::new(
                                egui::RichText::new(lbl).size(9.5).strong().color(txt),
                            )
                            .fill(fill)
                            .stroke(Stroke::new(1.0_f32, stroke))
                            .corner_radius(crate::modern_ui::theme::corner(4)),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(tip)
                        .clicked()
                    {
                        match kind {
                            0 => tap_tempo(state, modern, audio, now),
                            _ => {
                                modern.pedal_tap = !modern.pedal_tap;
                                audio.send_command(AudioCommand::Program(ProgramEdit::PedalTap(
                                    modern.pedal_tap,
                                )));
                            }
                        }
                    }
                }
            });
        });
}

/// The layout switch of a row too narrow for [`layout_group`].
pub(super) fn layout_menu(ui: &mut Ui, modern: &mut ModernUiState) {
    ui.menu_button(egui::RichText::new("More").size(10.5), |ui| {
        for (label, mode) in [
            ("Auto layout", LayoutMode::Auto),
            ("Inline layout", LayoutMode::Inline),
            ("2×2 layout", LayoutMode::Stacked),
            ("Tabs layout", LayoutMode::Compact),
        ] {
            if ui.selectable_label(modern.layout == mode, label).clicked() {
                modern.layout = mode;
                ui.close_menu();
            }
        }
    });
}

pub(super) fn layout_group(ui: &mut Ui, modern: &mut ModernUiState) {
    // Segmented Responsive Layout Switcher [ Auto | Inline | 2x2 | Tabs ] (exact 24px height)
    egui::Frame::NONE
        .fill(theme::bg_inset())
        .stroke(Stroke::new(1.0_f32, theme::border_subtle()))
        .corner_radius(crate::modern_ui::theme::corner(6))
        .inner_margin(egui::Margin::symmetric(2, 0))
        .show(ui, |ui| {
            ui.set_height(GROUP_CONTENT);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.spacing_mut().button_padding.y = 0.0;
                for (lbl, mode, tip) in [
                    (
                        "Auto",
                        LayoutMode::Auto,
                        "Automatic responsive layout (2x2 / Inline / Tabs)",
                    ),
                    (
                        "Inline",
                        LayoutMode::Inline,
                        "All 4 engine bays side-by-side (horizontal scroll if narrow)",
                    ),
                    (
                        "2×2",
                        LayoutMode::Stacked,
                        "2×2 studio console grid (Organ/Piano + Synth/Effects)",
                    ),
                    (
                        "Tabs",
                        LayoutMode::Compact,
                        "Single focused bay with section tabs",
                    ),
                ] {
                    let active = modern.layout == mode;
                    let fill = if active {
                        theme::bg_surface_3()
                    } else {
                        Color32::TRANSPARENT
                    };
                    let txt = if active {
                        theme::text_primary()
                    } else {
                        text_muted()
                    };
                    if ui
                        .add_sized(
                            [0.0, 18.0],
                            egui::Button::new(
                                egui::RichText::new(lbl).size(9.5).strong().color(txt),
                            )
                            .fill(fill)
                            .stroke(Stroke::NONE)
                            .corner_radius(crate::modern_ui::theme::corner(4)),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(tip)
                        .clicked()
                    {
                        modern.layout = mode;
                    }
                }
            });
        });
}

pub(super) fn scale_group(ui: &mut Ui, modern: &mut ModernUiState) {
    let window = shortcuts::window_size(ui.ctx());
    // Grouped Font / UI Scale capsule [ A-  100%  A+ ] (uniform 24px height)
    egui::Frame::NONE
        .fill(theme::bg_inset())
        .stroke(Stroke::new(1.0_f32, theme::border_subtle()))
        .corner_radius(crate::modern_ui::theme::corner(6))
        .inner_margin(egui::Margin::symmetric(4, 0))
        .show(ui, |ui| {
            ui.set_height(GROUP_CONTENT);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().button_padding.y = 0.0;
                ui.spacing_mut().item_spacing.x = 3.0;
                if ui
                    .add_sized(
                        [22.0, 18.0],
                        egui::Button::new(
                            egui::RichText::new("A-")
                                .size(9.5)
                                .strong()
                                .color(theme::text_secondary()),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE)
                        .corner_radius(crate::modern_ui::theme::corner(4)),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Decrease UI & font size")
                    .clicked()
                {
                    modern.ui_scale = shortcuts::step_down(modern.ui_scale, window);
                }
                let applied = shortcuts::applied_zoom(modern.ui_scale, window);
                ui.label(
                    egui::RichText::new(format!("{}%", (applied * 100.0).round() as u32))
                        .size(9.5)
                        .monospace()
                        .color(theme::text_primary()),
                );
                if ui
                    .add_sized(
                        [22.0, 18.0],
                        egui::Button::new(
                            egui::RichText::new("A+")
                                .size(9.5)
                                .strong()
                                .color(theme::text_secondary()),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE)
                        .corner_radius(crate::modern_ui::theme::corner(4)),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(
                        "Increase UI & font size (above 140%, as far as the window allows)",
                    )
                    .clicked()
                {
                    modern.ui_scale = shortcuts::step_up(modern.ui_scale, window);
                }
            });
        });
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
    fn the_groups_show_their_choices() {
        let mut modern = ModernUiState::new(true);
        let seen = texts(|ui| {
            layout_group(ui, &mut modern);
            scale_group(ui, &mut modern);
        });
        for label in ["Auto", "Inline", "2×2", "Tabs", "A-", "100%", "A+"] {
            assert!(seen.iter().any(|t| t == label), "{label}");
        }
    }

    #[test]
    fn the_label_shows_the_zoom_on_screen() {
        let ctx = egui::Context::default();
        let mut modern = ModernUiState::new(true);
        modern.ui_scale = 3.0;
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1440.0, 1040.0),
            )),
            ..Default::default()
        };
        let out = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| scale_group(ui, &mut modern));
        });
        assert!(out.shapes.iter().any(|s| matches!(
            &s.shape,
            egui::Shape::Text(t) if t.galley.text() == "200%"
        )));
        assert_eq!(modern.ui_scale, 3.0, "drawing keeps the stored size");
    }

    #[test]
    fn the_clock_reads_external_only_while_tempos_arrive_and_the_setting_is_on() {
        let mut modern = ModernUiState::new(false);
        modern.follow_midi_clock = true;
        assert!(!modern.external_clock(0.0));
        modern.follow_external_tempo(98.0, 10.0);
        assert_eq!(modern.bpm, 98.0);
        assert!(modern.external_clock(10.9));
        assert!(!modern.external_clock(11.1), "the clock stopped");
        modern.follow_midi_clock = false;
        assert!(!modern.external_clock(10.1));
    }

    #[test]
    fn the_pill_is_labelled_ext_while_following() {
        let (audio, _rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(false);
        modern.follow_midi_clock = true;
        for (label, at) in [("CLK", None), ("EXT", Some(0.0))] {
            modern.ext_clock_at = at;
            let ctx = egui::Context::default();
            let out = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    clock_group(ui, &mut state, &mut modern, &audio, 0.0)
                });
            });
            let shown = out
                .shapes
                .iter()
                .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == label));
            assert!(shown, "{label}");
        }
    }
}
