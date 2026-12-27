//! Overview of the manual (p.10): the effect choices it lists, clicked in the Effects bay and
//! read back from the engine.

use super::render_effects_bay;
use crate::audio::{apply_audio_command, standalone_engine, AudioCommand, AudioHandle};
use crate::modern_ui::state::ModernUiState;
use crate::panel::Stage4PanelState;
use egui::{Event, Modifiers, Pos2, Rect, Vec2};
use nord_core::engine::Stage4Engine;
use nord_core::fx::{ReverbColor, ReverbModel};

struct Bay {
    ctx: egui::Context,
    state: Stage4PanelState,
    modern: ModernUiState,
    audio: AudioHandle,
    rx: crossbeam_channel::Receiver<AudioCommand>,
    engine: Stage4Engine,
    texts: Vec<(String, Pos2)>,
    time: f64,
}

fn collect(shape: &egui::Shape, out: &mut Vec<(String, Pos2)>) {
    match shape {
        egui::Shape::Text(t) => out.push((
            t.galley.text().to_string(),
            t.galley.rect.translate(t.pos.to_vec2()).center(),
        )),
        egui::Shape::Vec(v) => v.iter().for_each(|s| collect(s, out)),
        _ => {}
    }
}

impl Bay {
    fn new() -> Self {
        let (audio, rx) = AudioHandle::new();
        let mut bay = Self {
            ctx: egui::Context::default(),
            state: Stage4PanelState::default(),
            modern: ModernUiState::new(true),
            audio,
            rx,
            engine: standalone_engine(48_000.0),
            texts: Vec::new(),
            time: 0.0,
        };
        bay.frame(vec![]);
        bay
    }

    fn frame(&mut self, events: Vec<Event>) {
        // half a second apart, so two clicks never read as a double click
        self.time += 0.5;
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(760.0, 600.0))),
            events,
            time: Some(self.time),
            ..Default::default()
        };
        let ctx = self.ctx.clone();
        let out = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                render_effects_bay(ui, &mut self.state, &mut self.modern, &self.audio);
            });
        });
        self.texts.clear();
        for s in &out.shapes {
            collect(&s.shape, &mut self.texts);
        }
        let mut vol = 0.8;
        for cmd in self.rx.try_iter() {
            apply_audio_command(cmd, &mut self.engine, &mut vol);
        }
    }

    fn click(&mut self, label: &str) {
        let found = self.texts.iter().find(|(t, _)| t == label);
        let pos = found.unwrap_or_else(|| panic!("no {label:?} on screen")).1;
        let button = |pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(pos)]);
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)]);
        self.frame(vec![]);
    }
}

#[test]
fn every_reverb_room_and_voicing_reaches_the_engine() {
    let mut bay = Bay::new();
    for (label, model) in [
        ("Spring", ReverbModel::Spring),
        ("Booth", ReverbModel::Booth),
        ("Room", ReverbModel::Room),
        ("Stage", ReverbModel::Stage),
        ("Hall", ReverbModel::Hall),
        ("Cath", ReverbModel::Cathedral),
    ] {
        bay.click(label);
        assert_eq!(bay.engine.fx_chains[0].reverb_model, model, "{label}");
    }
    for (label, color) in [("Bright", ReverbColor::Bright), ("Dark", ReverbColor::Dark)] {
        bay.click(label);
        assert_eq!(bay.engine.fx_chains[0].reverb_color, color, "{label}");
    }
    // CHORALE (the Variation of the other types) is one flag that combines with Dark and Bright
    assert!(!bay.engine.fx_chains[0].reverb_variation);
    bay.click("Chor");
    assert!(bay.engine.fx_chains[0].reverb_variation);
    assert_eq!(bay.engine.fx_chains[0].reverb_color, ReverbColor::Dark);
}

#[test]
fn the_compressor_fast_mode_reaches_the_engine() {
    let mut bay = Bay::new();
    bay.click("Fast");
    assert!(bay.engine.fx_chains[0].comp_fast);
    bay.click("Fast");
    assert!(!bay.engine.fx_chains[0].comp_fast);
}

#[test]
fn the_delay_analog_mode_reaches_the_engine() {
    let mut bay = Bay::new();
    bay.click("Ana");
    assert!(bay.engine.fx_chains[0].delay_analog);
}
