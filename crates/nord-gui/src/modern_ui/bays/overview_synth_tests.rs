//! Overview of the manual (p.10): the Synth's unison and LFO controls, clicked in the Synth bay
//! and read back from the engine.

use super::render_synth_bay;
use crate::audio::{apply_audio_command, standalone_engine, AudioCommand, AudioHandle};
use crate::modern_ui::state::ModernUiState;
use crate::panel::Stage4PanelState;
use egui::{Event, Modifiers, Pos2, Rect, Vec2};
use nord_core::engine::Stage4Engine;
use nord_core::synth_types::{LfoDestination, LfoShape};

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
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(760.0, 900.0))),
            events,
            time: Some(self.time),
            ..Default::default()
        };
        let ctx = self.ctx.clone();
        let out = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                render_synth_bay(ui, &mut self.state, &mut self.modern, &self.audio);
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

    fn at(&self, label: &str) -> Pos2 {
        let found = self.texts.iter().find(|(t, _)| t == label);
        found.unwrap_or_else(|| panic!("no {label:?} on screen")).1
    }

    fn click(&mut self, label: &str) {
        self.press(self.at(label));
    }

    /// The Unison chip `level`: the digit on the row of the UNISON caption, to its right.
    fn click_unison(&mut self, level: &str) {
        let caption = self.at("UNISON");
        let chip = self
            .texts
            .iter()
            .find(|(t, p)| t == level && (p.y - caption.y).abs() < 8.0 && p.x > caption.x);
        let pos = chip.unwrap_or_else(|| panic!("no unison chip {level}")).1;
        self.press(pos);
    }

    fn press(&mut self, pos: Pos2) {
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
fn the_unison_chips_and_the_lfo_controls_reach_the_engine() {
    let mut bay = Bay::new();
    assert_eq!(bay.engine.synth_a.unison, 0);
    for (label, level) in [("1", 1), ("2", 2), ("3", 3)] {
        bay.click_unison(label);
        assert_eq!(bay.engine.synth_a.unison, level, "unison {label}");
    }
    bay.click_unison("3");
    assert_eq!(bay.engine.synth_a.unison, 0, "a lit chip switches off");

    bay.click("Env & LFO");
    for (label, shape) in [
        ("Saw", LfoShape::Saw),
        ("Sqr", LfoShape::Square),
        ("S&H", LfoShape::SampleAndHold),
        ("Tri", LfoShape::Triangle),
    ] {
        bay.click(label);
        assert_eq!(bay.engine.synth_a.lfo_shape, shape, "{label}");
    }
    for (label, dest) in [
        ("Osc", LfoDestination::OscPitch),
        ("Ctrl", LfoDestination::OscCtrl),
        ("Flt", LfoDestination::FilterCutoff),
    ] {
        bay.click(label);
        assert_eq!(bay.engine.synth_a.lfo_dest, dest, "{label}");
    }
}
