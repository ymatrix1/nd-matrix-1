//! Manual chapter 3, "Getting started" (p.11-18), driven through the Modern UI widgets.

use super::bays::{render_effects_bay, render_organ_bay};
use super::overlays::render_save_modal;
use super::shell::render_morph_ribbon;
use super::{shortcuts, ModernUiState};
use crate::audio::{apply_audio_command, standalone_engine, AudioCommand, AudioHandle};
use crate::library::BackupLibraryState;
use crate::panel::Stage4PanelState;
use egui::{Event, Modifiers, Pos2, Rect, Vec2};
use nord_core::engine::Stage4Engine;

/// What a test draws each frame.
#[derive(Clone, Copy)]
enum View {
    Ribbon,
    Organ,
    Effects,
    Save,
}

struct App {
    view: View,
    ctx: egui::Context,
    state: Stage4PanelState,
    modern: ModernUiState,
    audio: AudioHandle,
    rx: crossbeam_channel::Receiver<AudioCommand>,
    engine: Stage4Engine,
    library: BackupLibraryState,
    texts: Vec<(String, Rect)>,
}

fn collect(shape: &egui::Shape, out: &mut Vec<(String, Rect)>) {
    match shape {
        egui::Shape::Text(t) => out.push((
            t.galley.text().to_string(),
            t.galley.rect.translate(t.pos.to_vec2()),
        )),
        egui::Shape::Vec(v) => v.iter().for_each(|s| collect(s, out)),
        _ => {}
    }
}

impl App {
    fn new(view: View) -> Self {
        let (audio, rx) = AudioHandle::new();
        let mut app = Self {
            view,
            ctx: egui::Context::default(),
            state: Stage4PanelState::default(),
            modern: ModernUiState::new(true),
            audio,
            rx,
            engine: standalone_engine(48_000.0),
            library: BackupLibraryState::new(),
            texts: Vec::new(),
        };
        app.modern.save_modal_open = matches!(view, View::Save);
        app.frame(Vec::new());
        // a window takes a frame to find its size
        app.frame(Vec::new());
        app
    }

    fn frame(&mut self, events: Vec<Event>) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 700.0))),
            events,
            ..Default::default()
        };
        let ctx = self.ctx.clone();
        let out = ctx.run(input, |ctx| {
            shortcuts::handle(ctx, &self.state, &mut self.modern, true);
            if matches!(self.view, View::Save) {
                render_save_modal(
                    ctx,
                    &mut self.state,
                    &mut self.modern,
                    &self.audio,
                    &self.library,
                );
                return;
            }
            egui::CentralPanel::default().show(ctx, |ui| match self.view {
                View::Ribbon => {
                    render_morph_ribbon(ui, &mut self.state, &mut self.modern, &self.audio)
                }
                View::Effects => {
                    render_effects_bay(ui, &mut self.state, &mut self.modern, &self.audio)
                }
                _ => render_organ_bay(ui, &mut self.state, &mut self.modern, &self.audio),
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

    fn rect(&self, label: &str) -> Rect {
        self.texts
            .iter()
            .find(|(t, _)| t == label)
            .unwrap_or_else(|| panic!("no {label:?} on screen"))
            .1
    }

    fn click_at(&mut self, pos: Pos2) {
        let button = |pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(pos)]);
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)]);
        self.frame(Vec::new());
    }

    fn click(&mut self, label: &str) {
        let pos = self.rect(label).center();
        self.click_at(pos);
    }

    /// Drags the knob above the label `label` up by `dy` points.
    fn turn(&mut self, label: &str, dy: f32) {
        let pos = self.rect(label).center() - Vec2::new(0.0, 20.0);
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(pos)]);
        self.frame(vec![button(pos, true)]);
        for i in 1..=4 {
            let at = pos - Vec2::new(0.0, dy * i as f32 / 4.0);
            self.frame(vec![Event::PointerMoved(at)]);
        }
        self.frame(vec![button(pos - Vec2::new(0.0, dy), false)]);
        self.frame(Vec::new());
    }

    fn escape(&mut self) {
        self.frame(vec![Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
    }
}

#[test]
fn escape_leaves_the_settings_menu_and_the_preset_list() {
    let mut app = App::new(View::Ribbon);
    app.modern.settings_open = true;
    app.modern.browser_open = true;
    app.escape();
    assert!(!app.modern.settings_open && !app.modern.browser_open);
}

#[test]
fn escape_and_cancel_abort_a_store() {
    let mut app = App::new(View::Save);
    let saved = app.modern.user_presets.len();
    app.escape();
    assert!(!app.modern.save_modal_open);
    assert_eq!(
        app.modern.user_presets.len(),
        saved,
        "Escape stored nothing"
    );
    let mut app = App::new(View::Save);
    app.click("Cancel");
    assert!(!app.modern.save_modal_open);
    assert_eq!(app.modern.user_presets.len(), saved, "nothing was stored");
}

#[test]
fn a_second_store_press_saves_under_the_typed_name() {
    let mut app = App::new(View::Save);
    app.modern.save_name = "Glass Keys".into();
    app.frame(Vec::new());
    app.click("Save as New Preset");
    assert!(!app.modern.save_modal_open);
    assert_eq!(app.modern.user_presets[0].name, "Glass Keys");
    assert_eq!(app.state.prog_title, "Glass Keys");
}

#[test]
fn the_organ_on_button_turns_the_whole_section_off_and_on() {
    let mut app = App::new(View::Organ);
    let title = app.rect("ORGAN");
    let power = Pos2::new(title.left() - 17.0, title.center().y);
    assert!(app.state.organ_a_active);
    app.click_at(power);
    assert!(!app.state.organ_a_active && !app.state.organ_b_active);
    assert_eq!(app.engine.scene.scene_1_mask & 0b11, 0);
    app.click_at(power);
    assert!(app.state.organ_a_active);
    assert_eq!(app.engine.scene.scene_1_mask & 0b11, 0b01, "layer A on");
}

#[test]
fn a_fresh_split_is_one_mid_point_at_c4() {
    let mut app = App::new(View::Ribbon);
    app.click("C4");
    let splits = &app.engine.split_router.splits;
    assert_eq!(
        [splits[0].enabled, splits[1].enabled, splits[2].enabled],
        [false, true, false]
    );
    assert_eq!(splits[1].midi_note, 60);
}

#[test]
fn the_scene_buttons_switch_between_scene_one_and_two() {
    let mut app = App::new(View::Ribbon);
    assert!(!app.modern.scene_ii, "scene I at first");
    app.click("II");
    assert!(app.modern.scene_ii && app.engine.scene.scene_2_active);
    app.click("I");
    assert!(!app.modern.scene_ii && !app.engine.scene.scene_2_active);
}

#[test]
fn the_delay_button_feedback_and_clock_reach_the_engine() {
    let mut app = App::new(View::Effects);
    app.click("DELAY");
    assert!(app.engine.fx_chains[0].delay_enabled);
    let feedback = app.engine.fx_chains[0].delay_feedback;
    app.turn("Fdbk", 20.0);
    assert!(app.engine.fx_chains[0].delay_feedback > feedback);
    // the boxes are Mod 1's and then the Delay's
    let clocks: Vec<Rect> = app
        .texts
        .iter()
        .filter(|(t, _)| t == "Clk")
        .map(|(_, r)| *r)
        .collect();
    app.click_at(clocks[1].center());
    app.click("1/8");
    assert!(app.engine.fx_chains[0].delay_clock_sync);
    assert!(app.engine.fx_chains[0].mod1_sync_beats.is_none());
    // the TEMPO knob shows the division while it follows the clock: the Delay box and the readout
    app.frame(Vec::new());
    assert_eq!(app.texts.iter().filter(|(t, _)| t == "1/8").count(), 2);
    app.click("DELAY");
    assert!(!app.engine.fx_chains[0].delay_enabled);
}
