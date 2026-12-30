//! The Effects bay driven by clicks and drags, its commands applied to an engine.

use super::effects::render_effects_bay;
use crate::audio::{apply_audio_command, standalone_engine, AudioCommand, AudioHandle};
use crate::modern_ui::state::ModernUiState;
use crate::panel::Stage4PanelState;
use egui::{Event, Modifiers, Pos2, Rect, Vec2};
use nord_core::cbin::ProgramDecoded;
use nord_core::engine::Stage4Engine;
use nord_core::fx::{AmpCabinet, DelayFeedbackFx, DelayFilterMode, Mod2Type, ReverbModel};

pub(super) struct Bay {
    pub(super) ctx: egui::Context,
    pub(super) state: Stage4PanelState,
    pub(super) modern: ModernUiState,
    audio: AudioHandle,
    rx: crossbeam_channel::Receiver<AudioCommand>,
    pub(super) engine: Stage4Engine,
    pub(super) texts: Vec<(String, Rect)>,
    /// Radii of the painted circles (LED dots).
    pub(super) circles: Vec<f32>,
    time: f64,
}

fn collect(shape: &egui::Shape, out: &mut Vec<(String, Rect)>, circles: &mut Vec<f32>) {
    match shape {
        egui::Shape::Text(t) => out.push((
            t.galley.text().to_string(),
            t.galley.rect.translate(t.pos.to_vec2()),
        )),
        egui::Shape::Vec(v) => v.iter().for_each(|s| collect(s, out, circles)),
        egui::Shape::Circle(c) => circles.push(c.radius),
        _ => {}
    }
}

impl Bay {
    pub(super) fn new() -> Self {
        let (audio, rx) = AudioHandle::new();
        let mut bay = Self {
            ctx: egui::Context::default(),
            state: Stage4PanelState::default(),
            modern: ModernUiState::new(true),
            audio,
            rx,
            engine: standalone_engine(48_000.0),
            texts: Vec::new(),
            circles: Vec::new(),
            time: 0.0,
        };
        bay.frame(vec![]);
        bay
    }

    pub(super) fn frame(&mut self, events: Vec<Event>) {
        self.frame_with(Modifiers::default(), events);
    }

    pub(super) fn frame_with(&mut self, modifiers: Modifiers, events: Vec<Event>) {
        // half a second apart, so two gestures never read as a double click (knob reset)
        self.time += 0.5;
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(760.0, 600.0))),
            events,
            modifiers,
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
        self.circles.clear();
        for s in &out.shapes {
            collect(&s.shape, &mut self.texts, &mut self.circles);
        }
        let mut vol = 0.8;
        for cmd in self.rx.try_iter() {
            apply_audio_command(cmd, &mut self.engine, &mut vol);
        }
    }

    /// Centre of the painted text `label` (the first one).
    pub(super) fn at(&self, label: &str) -> Pos2 {
        self.texts
            .iter()
            .find(|(t, _)| t == label)
            .unwrap_or_else(|| panic!("no {label:?} on screen"))
            .1
            .center()
    }

    pub(super) fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    pub(super) fn click(&mut self, label: &str) {
        let p = self.at(label);
        self.frame(vec![Event::PointerMoved(p)]);
        self.frame(vec![Self::button(p, true)]);
        self.frame(vec![Self::button(p, false)]);
        self.frame(vec![]);
    }

    /// Drags the knob above the `nth` label `label` up by `dy` points.
    pub(super) fn turn(&mut self, label: &str, nth: usize, dy: f32) {
        let text = self.texts.iter().filter(|(t, _)| t == label).nth(nth);
        let p = text.expect("knob label").1.center() - Vec2::new(0.0, 20.0);
        self.frame(vec![Event::PointerMoved(p)]);
        self.frame(vec![Self::button(p, true)]);
        for i in 1..=4 {
            self.frame(vec![Event::PointerMoved(
                p - Vec2::new(0.0, dy * i as f32 / 4.0),
            )]);
        }
        self.frame(vec![Self::button(p - Vec2::new(0.0, dy), false)]);
        self.frame(vec![]);
    }

    pub(super) fn load(&mut self, prog: &ProgramDecoded) {
        self.state.apply_program(prog);
        self.modern.sync_program(&mut self.state);
        let mut vol = 0.8;
        let cmd = AudioCommand::LoadProgram(Box::new(prog.clone()));
        apply_audio_command(cmd, &mut self.engine, &mut vol);
        self.frame(vec![]);
    }
}

#[test]
fn a_knob_edits_only_the_chain_of_the_selected_tab() {
    let mut bay = Bay::new();
    let before: Vec<f32> = bay.engine.fx_chains.iter().map(|f| f.delay_mix).collect();
    bay.click("Pno");
    bay.turn("Mix", 0, 30.0);
    let after: Vec<f32> = bay.engine.fx_chains.iter().map(|f| f.delay_mix).collect();
    assert_ne!(after[2], before[2], "Piano A follows");
    for i in [0, 1, 3, 4, 5, 6] {
        assert_eq!(after[i], before[i], "chain {i} is another layer");
    }
}

#[test]
fn after_a_load_a_knob_starts_from_the_program_and_keeps_the_type() {
    let mut prog = ProgramDecoded::default();
    let fx = &mut prog.piano.fx_a;
    fx.reverb_enabled = true;
    fx.reverb_amount = 0.8;
    let mut bay = Bay::new();
    bay.load(&prog);
    let model = bay.engine.fx_chains[2].reverb_model;
    assert_ne!(model, ReverbModel::Off);
    bay.click("Pno");
    bay.turn("Mix", 1, -5.0);
    let chain = &bay.engine.fx_chains[2];
    assert_eq!(chain.reverb_model, model);
    assert!(
        chain.reverb_mix > 0.7 && chain.reverb_mix < 0.8,
        "a small turn down from 0.8, got {}",
        chain.reverb_mix
    );
}

#[test]
fn the_comp_button_switches_the_layer_compressor() {
    let mut bay = Bay::new();
    bay.click("COMP");
    assert!(bay.engine.fx_chains[0].comp_enabled);
    assert!(!bay.engine.fx_chains[2].comp_enabled, "Piano untouched");
    bay.click("COMP");
    assert!(!bay.engine.fx_chains[0].comp_enabled);
}

#[test]
fn an_untouched_bay_shows_the_engine_defaults() {
    let mut bay = Bay::new();
    bay.at("Off");
    assert_eq!(bay.engine.fx_chains[0].mod2_type, Mod2Type::Off);
    assert!(!bay.engine.fx_chains[0].delay_ping_pong);
    bay.click("PP");
    assert!(bay.engine.fx_chains[0].delay_ping_pong, "PP was not lit");
}

#[test]
fn the_lit_room_switches_the_reverb_off() {
    let mut bay = Bay::new();
    bay.click("Hall");
    assert_eq!(bay.engine.fx_chains[0].reverb_model, ReverbModel::Hall);
    bay.click("Hall");
    assert_eq!(bay.engine.fx_chains[0].reverb_model, ReverbModel::Off);
}

#[test]
fn nothing_is_editable_while_the_racks_are_off() {
    let mut bay = Bay::new();
    bay.state
        .fx_ui
        .chains
        .iter_mut()
        .for_each(|c| c.rack_on = false);
    bay.frame(vec![]);
    let mix = bay.engine.fx_chains[0].delay_mix;
    bay.click("DELAY");
    bay.turn("Mix", 0, 30.0);
    assert!(!bay.engine.fx_chains[0].delay_enabled);
    assert_eq!(bay.engine.fx_chains[0].delay_mix, mix);
}

#[test]
fn the_shift_functions_reach_the_engine() {
    let mut bay = Bay::new();
    bay.click("Var 1");
    bay.click("Var");
    bay.click("Var 2");
    bay.click("Var 3");
    let c = &bay.engine.fx_chains[0];
    assert!(c.mod1_variation && c.mod2_variation);
    assert!(c.delay_fx_variation && c.amp_variation);
}

#[test]
fn the_amp_unit_has_an_on_button_a_model_and_a_frequency_knob() {
    let mut bay = Bay::new();
    bay.click("EQ only");
    bay.click("JC");
    assert_eq!(bay.engine.fx_chains[0].amp_cabinet, AmpCabinet::Jc);
    bay.click("AMP / EQ");
    assert_eq!(bay.engine.fx_chains[0].amp_cabinet, AmpCabinet::Off);
    let before = bay.engine.fx_chains[0].eq_mid_freq_hz;
    bay.turn("Freq", 0, 20.0);
    let after = bay.engine.fx_chains[0].eq_mid_freq_hz;
    assert!(after > before, "{after} Hz after turning up from {before}");
    assert!(
        (0..128).any(|i| nord_core::fx::eq_freq_hz_from_norm(i as f32 / 127.0) == after),
        "{after} is a step of the knob"
    );
}

#[test]
fn a_filter_model_turns_the_mid_knob_into_res() {
    let mut bay = Bay::new();
    bay.click("EQ only");
    bay.click("LP 24");
    bay.turn("Res", 0, 40.0);
    assert_eq!(bay.engine.fx_chains[0].amp_cabinet, AmpCabinet::LpFilter);
    assert!(bay.engine.fx_chains[0].eq_filter_res > 0.0);
}

#[test]
fn delay_tempo_effect_filter_and_clock_reach_the_engine() {
    let mut bay = Bay::new();
    // the harness loses a drag that is the first gesture: click the current tab first
    bay.click("Org");
    bay.turn("Tempo", 0, 20.0);
    let ms = bay.engine.fx_chains[0].delay_time_ms;
    assert!(ms < 250.0, "a higher tempo is a shorter time, got {ms}");
    assert!((0..128).any(|i| nord_core::fx::delay_time_ms_from_index(i) == ms));
    bay.click("BYP");
    bay.click("FLAM");
    bay.click("Flt");
    bay.click("HP");
    bay.click("Clk");
    bay.click("1/8");
    let c = &bay.engine.fx_chains[0];
    assert_eq!(c.delay_fx, DelayFeedbackFx::Flam);
    assert_eq!(c.delay_filter, DelayFilterMode::Hp);
    assert!(c.mod1_sync_beats.is_some(), "the first Clk box is Mod 1");
}

#[test]
fn tap_set_takes_the_time_between_presses() {
    let mut bay = Bay::new();
    bay.click("Tap");
    bay.click("Tap");
    // `Bay::frame` advances half a second a frame and a click takes four frames
    assert_eq!(bay.engine.fx_chains[0].delay_time_ms, 1500.0);
}

#[test]
fn glob_shares_one_unit_from_the_edited_layer() {
    let mut bay = Bay::new();
    bay.click("Glob");
    assert_eq!(bay.engine.fx_sharing.delay_global, Some(0));
    assert_eq!(bay.engine.fx_sharing.comp_global, None);
    bay.click("Glob");
    assert_eq!(bay.engine.fx_sharing.delay_global, None);
}

#[test]
fn a_second_press_on_syn_steps_to_the_next_synth_layer() {
    let mut bay = Bay::new();
    bay.click("Syn");
    bay.click("Syn A");
    bay.click("PP");
    assert!(bay.engine.fx_chains[5].delay_ping_pong, "Synth B");
    assert!(!bay.engine.fx_chains[4].delay_ping_pong);
}

mod manual;

/// The owner's screen of the TWIN report: the Syn tab on layer C, TWIN lit. The edit reaches the
/// chain of Synth C only, so it is heard on that layer and not on any other.
#[test]
fn twin_on_the_syn_c_tab_changes_synth_c_only() {
    use nord_core::midi::MidiEvent;
    let render = |twin: bool, layer: u8| {
        let mut bay = Bay::new();
        bay.state.fx_ui.synth_layer = 2;
        bay.click("Syn");
        if twin {
            bay.click("EQ only");
            bay.click("TWIN");
            assert_eq!(bay.engine.fx_chains[6].amp_cabinet, AmpCabinet::Twin);
            for i in 0..6 {
                assert_eq!(
                    bay.engine.fx_chains[i].amp_cabinet,
                    AmpCabinet::Off,
                    "chain {i}"
                );
            }
        }
        let mut vol = 0.8;
        apply_audio_command(AudioCommand::SetSynthCLevel(0.9), &mut bay.engine, &mut vol);
        // only the layer under test is in the scene
        bay.engine.scene.scene_1_mask = 1 << layer;
        bay.engine.scene.scene_2_mask = 1 << layer;
        bay.engine.handle_midi(MidiEvent::NoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
        });
        let (mut l, mut r) = (vec![0.0; 24_000], vec![0.0; 24_000]);
        for (a, b) in l.chunks_mut(256).zip(r.chunks_mut(256)) {
            bay.engine.process_block(a, b);
        }
        assert!(l.iter().any(|v| v.abs() > 1e-4), "layer {layer} is silent");
        l
    };
    const PIANO_A: u8 = 2;
    const SYNTH_C: u8 = 6;
    assert_eq!(render(true, PIANO_A), render(false, PIANO_A));
    let (on, off) = (render(true, SYNTH_C), render(false, SYNTH_C));
    let energy = |x: &mut dyn Iterator<Item = f32>| x.map(|v| f64::from(v * v)).sum::<f64>();
    let diff = energy(&mut on.iter().zip(&off).map(|(a, b)| a - b));
    let db = 10.0 * (diff / energy(&mut off.iter().copied())).log10();
    println!("TWIN on Synth C: {db:.1} dB, piano: identical");
    assert!(db > -30.0, "{db}");
}
