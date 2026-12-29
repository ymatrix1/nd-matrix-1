//! The filter controls of the Synth bay driven with a real pointer: the chips and knobs must
//! leave the engine in the state they show (manual p.31-33).

use super::*;
use crate::audio::apply_audio_command;
use egui::{Event, Modifiers, PointerButton, Pos2, Rect, Shape, Vec2};
use nord_core::engine::Stage4Engine;
use nord_core::synth::FilterModel;

struct Filter {
    ctx: egui::Context,
    audio: AudioHandle,
    rx: crossbeam_channel::Receiver<AudioCommand>,
    modern: ModernUiState,
    v: SynthView,
    engine: Stage4Engine,
    texts: Vec<(String, Pos2)>,
    frames: u32,
}

impl Filter {
    fn new() -> Self {
        let (audio, rx) = AudioHandle::new();
        let modern = ModernUiState::new(true);
        let v = SynthView::from_state(&Stage4PanelState::default(), &modern);
        let mut ui = Self {
            ctx: egui::Context::default(),
            audio,
            rx,
            modern,
            v,
            engine: Stage4Engine::new(48_000.0),
            texts: Vec::new(),
            frames: 0,
        };
        // a tooltip after a hover is not the answer to a click
        ui.ctx.style_mut(|s| s.interaction.tooltip_delay = f32::MAX);
        ui.frame(Vec::new());
        ui
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.frames += 1;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 900.0))),
            time: Some(f64::from(self.frames) * 0.1),
            events,
            ..Default::default()
        };
        let out = self.ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                osc_filter::show(ui, &mut self.modern, &self.audio, &mut self.v, 0, false);
                filter_env::show(ui, &mut self.modern, &self.audio, &mut self.v, 0, false);
            });
        });
        self.texts = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) => Some((
                    t.galley.text().to_owned(),
                    t.galley.rect.translate(t.pos.to_vec2()).center(),
                )),
                _ => None,
            })
            .collect();
        let mut vol = 0.8;
        for cmd in self.rx.try_iter() {
            apply_audio_command(cmd, &mut self.engine, &mut vol);
        }
    }

    fn painted(&self, label: &str) -> bool {
        self.texts.iter().any(|(t, _)| t == label)
    }

    fn at(&self, label: &str) -> Pos2 {
        let found = self.texts.iter().find(|(t, _)| t == label);
        found.unwrap_or_else(|| panic!("no {label:?} on screen")).1
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    fn click(&mut self, label: &str) {
        let p = self.at(label);
        self.frame(vec![Event::PointerMoved(p), Self::button(p, true)]);
        self.frame(vec![Self::button(p, false)]);
        self.frame(Vec::new());
    }

    /// Drags the knob painted above `label` up.
    fn turn_up(&mut self, label: &str) {
        let from = self.at(label) - Vec2::new(0.0, 25.0);
        let to = from - Vec2::new(0.0, 40.0);
        self.frame(vec![Event::PointerMoved(from), Self::button(from, true)]);
        self.frame(vec![Event::PointerMoved(to)]);
        self.frame(vec![Self::button(to, false)]);
        self.frame(Vec::new());
    }
}

#[test]
fn the_filter_on_chip_bypasses_the_engine_filter() {
    let mut ui = Filter::new();
    ui.click("Filter On");
    assert!(!ui.v.tabs.filter.on && !ui.engine.synth_a.filter_on);
    ui.click("Filter On");
    assert!(ui.v.tabs.filter.on && ui.engine.synth_a.filter_on);
}

#[test]
fn turning_cutoff_with_the_filter_off_lights_the_chip_with_the_engine() {
    let mut ui = Filter::new();
    ui.v.cutoff = 500.0;
    ui.click("Filter On");
    assert!(!ui.engine.synth_a.filter_on);
    ui.turn_up("Cutoff");
    assert!(ui.v.cutoff > 500.0, "the knob moved");
    assert!(ui.engine.synth_a.filter_on);
    assert!(ui.v.tabs.filter.on, "the chip shows the engine filter on");
}

#[test]
fn the_lp_hp_chip_selects_the_stage_and_a_type_chip_leaves_it() {
    let mut ui = Filter::new();
    assert!(ui.painted("Res") && !ui.painted("Freq HP"));
    ui.click("LP+HP");
    assert!(ui.engine.synth_a.filter_raw3 && ui.v.tabs.filter.lp_hp);
    assert!(ui.painted("Freq HP") && !ui.painted("Res"));
    ui.click("LP24");
    assert!(!ui.engine.synth_a.filter_raw3 && !ui.v.tabs.filter.lp_hp);
    assert_eq!(ui.engine.synth_a.filter_model, FilterModel::Lp24);
    assert!(ui.painted("Res") && !ui.painted("Freq HP"));
}
