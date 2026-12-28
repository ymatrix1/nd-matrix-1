//! Manual p.23-26 behaviours of the Piano bay, driven through the rendered widgets.

use super::*;
use crate::audio::AudioCommand;
use egui::{Pos2, Rect, Shape};

struct Bay {
    ctx: egui::Context,
    audio: AudioHandle,
    rx: crossbeam_channel::Receiver<AudioCommand>,
    state: Stage4PanelState,
    modern: ModernUiState,
    library: BackupLibraryState,
}

impl Bay {
    fn new() -> Self {
        let (audio, rx) = AudioHandle::new();
        Self {
            ctx: egui::Context::default(),
            audio,
            rx,
            state: Stage4PanelState {
                loaded_piano_name: Some("White Grand#Stw B     XL".into()),
                ..Stage4PanelState::default()
            },
            modern: ModernUiState::new(true),
            library: BackupLibraryState::new(),
        }
    }

    /// One frame; returns every painted text with its rect.
    fn frame(&mut self, events: Vec<egui::Event>) -> Vec<(String, Rect)> {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(700.0, 900.0))),
            events,
            ..Default::default()
        };
        let out = self.ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                render_piano_bay(
                    ui,
                    &mut self.state,
                    &mut self.modern,
                    &self.audio,
                    &self.library,
                );
            });
        });
        out.shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) => Some((t.galley.text().to_owned(), t.visual_bounding_rect())),
                _ => None,
            })
            .collect()
    }

    fn find(&mut self, text: &str) -> Rect {
        self.frame(Vec::new());
        let shown = self.frame(Vec::new());
        let hit = shown.iter().find(|(t, _)| t == text);
        hit.unwrap_or_else(|| panic!("{text} not painted: {shown:?}"))
            .1
    }

    fn click(&mut self, pos: Pos2) {
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        self.frame(vec![
            egui::Event::PointerMoved(pos),
            button(true),
            button(false),
        ]);
    }

    fn click_text(&mut self, text: &str) {
        let at = self.find(text).center();
        self.click(at);
    }

    fn sent(&self) -> Vec<AudioCommand> {
        self.rx.try_iter().collect()
    }
}

#[test]
fn the_section_power_button_turns_the_piano_off_and_layer_a_back_on() {
    let mut bay = Bay::new();
    bay.state.piano_a_active = true;
    bay.state.piano_b_active = true;
    let title = bay.find("PIANO");
    // The power button sits left of the title, on the same row.
    let power = Pos2::new(title.left() - 16.0, title.center().y);
    bay.click(power);
    assert!(!bay.state.piano_a_active && !bay.state.piano_b_active);
    let off = |c: &AudioCommand| matches!(c, AudioCommand::SetLayerActive(2 | 3, false));
    assert_eq!(bay.sent().iter().filter(|c| off(c)).count(), 2);
    bay.click(power);
    assert!(bay.state.piano_a_active && !bay.state.piano_b_active);
}

#[test]
fn the_fx_chip_puts_the_effects_focus_on_the_piano() {
    let mut bay = Bay::new();
    assert_ne!(bay.state.fx_focus, 1);
    bay.click_text("FX");
    assert_eq!(bay.state.fx_focus, 1);
}

#[test]
fn the_header_names_the_model_with_its_size_letter() {
    let mut bay = Bay::new();
    bay.find("White Grand  XL");
}

#[test]
fn the_sixth_type_is_labelled_misc() {
    let mut bay = Bay::new();
    bay.click_text("Misc");
    assert!(bay.sent().iter().any(|c| matches!(
        c,
        AudioCommand::Piano(PianoEdit::LayerCategory {
            category: PianoCategory::Misc,
            ..
        })
    )));
}

#[test]
fn dyno_timbres_are_offered_for_electric_pianos_only() {
    let picks_dyno = |category: PianoCategory| {
        let mut bay = Bay::new();
        bay.state.piano_cat = category;
        bay.click_text("Dyno 1");
        bay.sent().iter().any(|c| {
            matches!(
                c,
                AudioCommand::Piano(PianoEdit::LayerTimbre {
                    timbre: PianoTimbre::Dyno1,
                    ..
                })
            )
        })
    };
    assert!(picks_dyno(PianoCategory::Electric));
    assert!(!picks_dyno(PianoCategory::Grand));
}

/// The chip of the missing piano's type flashes: its label colour follows the lit state.
#[test]
fn the_type_chip_of_a_missing_piano_flashes() {
    let colour_at = |time: f64, missing: Option<PianoCategory>, on: bool| {
        let mut bay = Bay::new();
        bay.state.piano_a_active = on;
        bay.library.piano_missing = [missing, None];
        let input = |time| egui::RawInput {
            time: Some(time),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(700.0, 900.0))),
            ..Default::default()
        };
        let mut shapes = Vec::new();
        for _ in 0..2 {
            let out = bay.ctx.run(input(time), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    render_piano_bay(
                        ui,
                        &mut bay.state,
                        &mut bay.modern,
                        &bay.audio,
                        &bay.library,
                    );
                });
            });
            shapes = out.shapes;
        }
        let text = shapes.into_iter().find_map(|s| match s.shape {
            Shape::Text(t) if t.galley.text() == "Upright" => Some(format!("{t:?}")),
            _ => None,
        });
        text.expect("Upright chip")
    };
    let upright = Some(PianoCategory::Upright);
    assert_ne!(colour_at(0.1, upright, true), colour_at(0.1, None, true));
    assert_eq!(colour_at(0.3, upright, true), colour_at(0.3, None, true));
    // a switched-off layer does not flash
    assert_eq!(colour_at(0.1, upright, false), colour_at(0.1, None, false));
}
