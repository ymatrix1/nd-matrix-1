//! The bays show what the engine plays after a program load, a layer switch, Layer Init, Sync and a
//! Layer Scene change. Drives the whole Modern UI headlessly and applies the sent commands to an
//! engine.

use super::state::SynthSubTab;
use super::zones::Section;
use super::{render_modern_ui, ModernUiState};
use crate::audio::{apply_audio_command, standalone_engine, AudioCommand, AudioHandle};
use crate::library::BackupLibraryState;
use crate::os_update_panel::OsUpdatePanel;
use crate::panel::Stage4PanelState;
use egui::{Event, Modifiers, Pos2, Rect, Vec2};
use nord_core::cbin::ProgramDecoded;
use nord_core::engine::Stage4Engine;
use nord_core::synth::{ArpMode, SynthOscMode};

struct Gui {
    ctx: egui::Context,
    state: Stage4PanelState,
    modern: ModernUiState,
    audio: AudioHandle,
    rx: crossbeam_channel::Receiver<AudioCommand>,
    library: BackupLibraryState,
    os: OsUpdatePanel,
    engine: Stage4Engine,
    time: f64,
    texts: Vec<(String, Rect)>,
}

impl Gui {
    fn new() -> Self {
        let (audio, rx) = AudioHandle::new();
        let mut modern = ModernUiState::new(true);
        modern.setup_wizard_open = false;
        modern.setup_banner_dismissed = true;
        let mut g = Self {
            ctx: egui::Context::default(),
            state: Stage4PanelState {
                sync_knobs_on_program_load: true,
                ..Default::default()
            },
            modern,
            audio,
            rx,
            library: BackupLibraryState::new(),
            os: OsUpdatePanel::with_args(None, None, &[]),
            engine: standalone_engine(48_000.0),
            time: 0.0,
            texts: Vec::new(),
        };
        g.frame(vec![]);
        g.frame(vec![]);
        g.drain();
        g
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.05;
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1600.0, 1400.0))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let out = self.ctx.clone().run(raw, |ctx| {
            render_modern_ui(
                ctx,
                &mut self.state,
                &mut self.modern,
                &self.audio,
                &mut self.library,
                &mut self.os,
            )
        });
        self.texts.clear();
        for c in &out.shapes {
            collect(&c.shape, &mut self.texts);
        }
    }

    fn drain(&mut self) -> Vec<AudioCommand> {
        let cmds: Vec<AudioCommand> = self.rx.try_iter().collect();
        let mut vol = 0.8;
        for c in &cmds {
            apply_audio_command(c.clone(), &mut self.engine, &mut vol);
        }
        cmds
    }

    fn has(&self, label: &str) -> bool {
        self.texts.iter().any(|(t, _)| t == label)
    }

    /// Clicks the `n`th painted text `label`, counted left to right, top to bottom.
    fn click(&mut self, label: &str, n: usize) {
        let mut hits: Vec<Rect> = self
            .texts
            .iter()
            .filter(|(t, _)| t == label)
            .map(|(_, r)| *r)
            .collect();
        hits.sort_by(|a, b| {
            (a.center().x, a.center().y)
                .partial_cmp(&(b.center().x, b.center().y))
                .unwrap()
        });
        let pos = hits[n].center();
        let button = |pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.time += 1.0;
        self.frame(vec![Event::PointerMoved(pos)]);
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)]);
        self.frame(vec![]);
    }

    fn load(&mut self, prog: &ProgramDecoded) {
        self.state.apply_program(prog);
        self.audio
            .send_command(AudioCommand::LoadProgram(Box::new(prog.clone())));
        self.frame(vec![]);
        self.drain();
    }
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

fn program() -> ProgramDecoded {
    let mut p = ProgramDecoded::default();
    p.global.scene_1_mask = 0b001_0101;
    p.global.scene_2_mask = 0b010_1010;
    p.global.section_enable_i = 0b111;
    p.global.section_enable_ii = 0b111;
    let a = &mut p.piano.layer_a;
    (a.octave, a.unison, a.dyn_comp, a.soft_release) = (1, 2, 3, false);
    let s = &mut p.synth.layer_a;
    (s.octave, s.detune) = (1, 7.0);
    p.synth.layer_b.octave = 0;
    p
}

fn layers(g: &Gui) -> [bool; 7] {
    let s = &g.state;
    [
        s.organ_a_active,
        s.organ_b_active,
        s.piano_a_active,
        s.piano_b_active,
        s.synth_a_active,
        s.synth_b_active,
        s.synth_c_active,
    ]
}

#[test]
fn a_fresh_window_shows_the_engine_values() {
    let g = Gui::new();
    let e = Stage4Engine::new(48_000.0);
    let m = &g.modern;
    assert_eq!(m.piano_soft_rel, e.piano_a.soft_release);
    assert_eq!(m.piano_dyn_comp, e.piano_a.dyn_comp);
    let s = &e.synth_a;
    assert_eq!(g.state.synth_waveform, s.waveform);
    assert_eq!(g.state.synth_detune, s.supersaw_detune);
    assert_eq!(g.state.synth_attack, s.attack_sec);
    assert_eq!(g.state.synth_decay, s.decay_sec);
    assert_eq!(m.osc_env_amt, s.osc_env_amount);
    assert_eq!(m.mod_atk, s.osc_env_attack_sec);
    assert_eq!(m.mod_dec, s.osc_env_decay_sec);
    assert_eq!(m.lfo_amt, s.lfo_amount);
    assert!((0.1 + m.lfo_rate * 19.9 - s.lfo_rate_hz).abs() < 1e-3);
    assert_eq!(m.synth_vibrato_idx, 0, "vibrato off");
}

#[test]
fn a_program_load_fills_the_strip_and_knob_values() {
    let mut g = Gui::new();
    g.load(&program());
    let m = &g.modern;
    assert_eq!(
        (
            g.state.piano_octave,
            m.piano_unison,
            m.piano_dyn_comp,
            m.piano_soft_rel
        ),
        (1, 2, 3, false)
    );
    assert_eq!(g.state.synth_octave, 1);
    assert!((g.state.synth_detune - 0.7).abs() < 1e-6);
}

#[test]
fn a_strip_click_sends_only_the_clicked_value_to_the_focused_organ_layer() {
    let mut g = Gui::new();
    g.modern.kb.select_layer(Section::Organ, 1);
    g.frame(vec![]);
    let before = g.engine.pedals.sustped;
    g.click("Sus", 0);
    let cmds = g.drain();
    assert_eq!(cmds.len(), 1, "{cmds:?}");
    assert_eq!(g.engine.pedals.sustped[0], before[0]);
    assert_ne!(g.engine.pedals.sustped[1], before[1]);
}

#[test]
fn string_res_belongs_to_the_focused_piano_layer() {
    let mut g = Gui::new();
    // The piano chips are drawn once a sound library is open.
    g.state.loaded_piano_name = Some("Test Grand".into());
    g.state.piano_b_active = true;
    g.modern.kb.select_layer(Section::Piano, 1);
    g.frame(vec![]);
    g.click("String Res", 0);
    g.drain();
    assert!(g.engine.piano_a.string_resonance_enabled);
    assert!(!g.engine.piano_b.string_resonance_enabled);
}

#[test]
fn sync_shows_the_live_drawbars_in_the_preset() {
    let mut g = Gui::new();
    g.state.organ_ui.live_bars = [1, 2, 3, 4, 5, 6, 7, 8, 0];
    g.click("Sync", 0);
    assert_eq!(g.state.organ_drawbars, [1, 2, 3, 4, 5, 6, 7, 8, 0]);
}

#[test]
fn layer_init_shows_the_initialised_values() {
    let mut g = Gui::new();
    g.state.organ_a_level = 0.3;
    g.state.organ_b_active = true;
    g.state.organ_ui.close_mic = true;
    g.state.synth_a_level = 0.3;
    g.state.synth_octave = 2;
    g.frame(vec![]);
    // "Init" texts by x: first the program title in the top bar, then the Organ and Synth chips,
    // which share the left column.
    g.click("Init", 1);
    g.click("Init", 2);
    g.drain();
    assert_eq!(g.state.organ_a_level, 0.8);
    assert!(!g.state.organ_b_active && !g.state.organ_ui.close_mic);
    assert_eq!((g.state.synth_a_level, g.state.synth_octave), (0.8, 0));
}

#[test]
fn layer_buttons_follow_the_layer_scene() {
    let mut g = Gui::new();
    g.load(&program());
    let scene_i = layers(&g);
    g.click("II", 0);
    g.drain();
    let scene_ii = layers(&g);
    assert_eq!(
        scene_ii,
        std::array::from_fn(|i| 0b010_1010 & (1 << i) != 0)
    );
    assert_ne!(scene_i, scene_ii);
    g.click("I", 0);
    assert_eq!(layers(&g), scene_i);
}

#[test]
fn octave_is_per_synth_layer() {
    let mut g = Gui::new();
    g.load(&program());
    g.state.synth_b_active = true;
    g.modern.kb.select_layer(Section::Synth, 1);
    g.frame(vec![]);
    // The strips' "-" buttons by x, then y: Organ, Synth, Piano.
    g.click("-", 1);
    g.drain();
    assert_eq!(g.engine.synth_b.octave_offset, -1);
    assert_eq!(g.state.synth_octave, 1, "Synth A keeps its own");
}

#[test]
fn run_restores_the_stored_arp_direction_and_marks_the_program_edited() {
    let mut g = Gui::new();
    let mut p = program();
    p.synth.layer_a.arp_enabled = true;
    p.synth.layer_a.arp.direction = 1;
    g.load(&p);
    let stored = g.engine.synth_a.arp_mode;
    assert_ne!(stored, ArpMode::Up);
    g.modern.synth_sub_tab = SynthSubTab::ArpGate;
    g.frame(vec![]);
    g.modern.dirty = false;
    g.click("Run", 0);
    g.drain();
    assert_eq!(g.engine.synth_a.arp_mode, ArpMode::Off);
    assert!(g.modern.dirty);
    g.click("Run", 0);
    g.drain();
    assert_eq!(g.engine.synth_a.arp_mode, stored);
}

#[test]
fn the_sound_line_names_the_oscillator_mode() {
    let mut g = Gui::new();
    let mut p = program();
    p.synth.layer_a.osc_mode = SynthOscMode::Fm;
    g.load(&p);
    assert!(g.has("Fm") && !g.has("Analog Warm Saw"));
}
