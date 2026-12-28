//! The Organ bay driven by clicks, its commands applied to an engine.

use super::render_organ_bay;
use crate::audio::{apply_audio_command, standalone_engine, AudioCommand, AudioHandle, OrganEdit};
use crate::midi_learn::targets::{resolve, TARGETS};
use crate::modern_ui::ladders::LEVEL_LEDS;
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::theme::{accent_organ, accent_piano};
use crate::panel::Stage4PanelState;
use egui::{Event, Modifiers, Pos2, Rect, Shape, Vec2};
use nord_core::engine::Stage4Engine;
use nord_core::organ::{RotarySpeed, STOP_ANGLE_LABELS};

struct Bay {
    ctx: egui::Context,
    state: Stage4PanelState,
    modern: ModernUiState,
    audio: AudioHandle,
    rx: crossbeam_channel::Receiver<AudioCommand>,
    engine: Stage4Engine,
    sent: Vec<OrganEdit>,
    shapes: Vec<Shape>,
    time: f64,
}

fn flatten(shape: Shape, out: &mut Vec<Shape>) {
    match shape {
        Shape::Vec(v) => v.into_iter().for_each(|s| flatten(s, out)),
        s => out.push(s),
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
            sent: Vec::new(),
            shapes: Vec::new(),
            time: 0.0,
        };
        bay.frame(vec![]);
        bay
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.5;
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(760.0, 700.0))),
            events,
            time: Some(self.time),
            ..Default::default()
        };
        let ctx = self.ctx.clone();
        let out = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                render_organ_bay(ui, &mut self.state, &mut self.modern, &self.audio);
            });
        });
        self.shapes.clear();
        for s in out.shapes {
            flatten(s.shape, &mut self.shapes);
        }
        let mut vol = 0.8;
        for cmd in self.rx.try_iter() {
            if let AudioCommand::Organ(e) = &cmd {
                self.sent.push(e.clone());
            }
            apply_audio_command(cmd, &mut self.engine, &mut vol);
        }
    }

    /// Centre of the first painted text `label`: the strip and the rotary row paint before the
    /// controls further down that share a label.
    fn at(&self, label: &str) -> Pos2 {
        self.shapes
            .iter()
            .find_map(|s| match s {
                Shape::Text(t) if t.galley.text() == label => {
                    Some(t.galley.rect.translate(t.pos.to_vec2()).center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("no {label:?} on screen"))
    }

    fn press(&mut self, p: Pos2) {
        let button = |pressed| Event::PointerButton {
            pos: p,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(p)]);
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)]);
        self.frame(vec![]);
    }

    fn click(&mut self, label: &str) {
        self.press(self.at(label));
    }

    /// Lit and total rects `width` wide, i.e. the segments of one kind of ladder.
    fn leds(&self, width: f32) -> (usize, usize) {
        let all: Vec<bool> = self
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect(r) if (r.rect.width() - width).abs() < 0.01 => {
                    Some(r.fill == accent_organ())
                }
                _ => None,
            })
            .collect();
        (all.iter().filter(|l| **l).count(), all.len())
    }

    fn drawbar_leds(&self) -> (usize, usize) {
        self.leds(3.0)
    }

    fn level_leds(&self) -> (usize, usize) {
        self.leds(4.0)
    }

    /// AUX KB LEDs lit.
    fn aux_lit(&self) -> usize {
        self.shapes
            .iter()
            .filter(|s| {
                matches!(s, Shape::Circle(c)
                    if (c.radius - 2.8).abs() < 0.01 && c.fill == accent_piano())
            })
            .count()
    }
}

#[test]
fn stop_mode_stays_on_while_the_speed_changes() {
    let mut bay = Bay::new();
    bay.click("Stop Mode");
    assert!(bay.engine.organ_a.rotary_stop_mode && bay.engine.organ_b.rotary_stop_mode);
    bay.click("Fast");
    assert_eq!(bay.engine.organ_a.rotary_speed, RotarySpeed::Fast);
    assert!(!bay.engine.organ_a.rotary_stop_mode, "fast still spins");
    assert!(bay.state.rotary_stop, "the mode is kept");
    // the slow position is now labelled and behaves as STOP
    bay.click("Stop");
    assert!(bay.engine.organ_a.rotary_stop_mode);
    bay.click("Stop Mode");
    assert!(!bay.engine.organ_a.rotary_stop_mode);
    bay.at("Slow");
}

#[test]
fn the_stop_angle_list_the_routing_and_the_mic_angle_reach_both_layers() {
    let mut bay = Bay::new();
    bay.click(STOP_ANGLE_LABELS[0]);
    bay.click(STOP_ANGLE_LABELS[4]);
    assert_eq!(bay.engine.organ_a.rotary_stop_angle, 4);
    assert_eq!(bay.engine.organ_b.rotary_stop_angle, 4);
    bay.click("Organ");
    assert!(!bay.engine.organ_a.rotary_enabled && !bay.engine.organ_b.rotary_enabled);
    bay.click("Organ");
    assert!(bay.engine.organ_b.rotary_enabled);
    bay.click("Mic Wide");
    assert_eq!(
        bay.engine.organ_b.rotary_mic_angle_deg,
        crate::audio::ANGLE_NARROW_DEG
    );
    bay.click("Mic Narrow");
    assert_eq!(
        bay.engine.organ_a.rotary_mic_angle_deg,
        crate::audio::ANGLE_WIDE_DEG
    );
}

#[test]
fn the_drawbar_ladders_show_the_preset_and_are_dark_in_drawbar_live() {
    let mut bay = Bay::new();
    // 88 8000 000: three full ladders of 8 and six dark ones
    assert_eq!(bay.drawbar_leds(), (24, 72));
    bay.click("Live");
    assert_eq!(bay.drawbar_leds(), (0, 72));
    bay.click("Preset");
    assert_eq!(bay.drawbar_leds(), (24, 72));
}

#[test]
fn the_level_ladders_follow_the_fader_and_a_switched_off_layer_is_dark() {
    let mut bay = Bay::new();
    bay.state.organ_a_level = 1.0;
    bay.state.organ_b_active = false;
    bay.frame(vec![]);
    assert_eq!(bay.level_leds(), (LEVEL_LEDS, 2 * LEVEL_LEDS));
}

#[test]
fn each_layer_has_its_own_aux_led() {
    let mut bay = Bay::new();
    assert_eq!(bay.aux_lit(), 0);
    bay.click("B");
    bay.click("Aux");
    assert_eq!(bay.aux_lit(), 1, "only layer B");
    bay.click("A");
    assert_eq!(bay.aux_lit(), 1, "B stays lit while A has the focus");
    bay.click("Aux");
    assert_eq!(bay.aux_lit(), 2);
}

#[test]
fn sync_writes_the_physical_positions_into_both_presets() {
    let mut bay = Bay::new();
    bay.state.organ_ui.live_bars = [1, 2, 3, 4, 5, 6, 7, 8, 0];
    bay.click("Sync");
    let bars = [1, 2, 3, 4, 5, 6, 7, 8, 0];
    assert_eq!(bay.engine.organ_a.drawbars, bars);
    assert_eq!(bay.engine.organ_b.drawbars, bars);
    for layer in 0..2 {
        assert!(bay.sent.contains(&OrganEdit::Drawbars { layer, bars }));
    }
}

#[test]
fn a_learned_drawbar_moved_in_preset_mode_is_where_drawbar_live_finds_it() {
    let mut bay = Bay::new();
    let target = &TARGETS[usize::from(resolve("drawbar_3_8").unwrap())];
    let mut vol = 0.8;
    apply_audio_command((target.command)(0.25), &mut bay.engine, &mut vol);
    (target.show)(&mut bay.state, &mut bay.modern, 0.25);
    bay.click("Live");
    assert_eq!(bay.state.organ_ui.live_bars[2], 2);
    // SYNC writes the shown positions into both presets
    bay.click("Sync");
    assert_eq!(bay.engine.organ_a.drawbars[2], 2);
    assert_eq!(bay.engine.organ_a.live_drawbars[2], 2);
}

#[test]
fn the_bars_are_named_for_the_model() {
    let mut bay = Bay::new();
    bay.at("5⅓'");
    bay.click("Vox");
    for name in ["II", "III", "IV", "Tone"] {
        bay.at(name);
    }
    bay.click("Farf");
    for name in ["BS16", "ST16", "OB8", "ST4"] {
        bay.at(name);
    }
    // every Farfisa ladder lights one half
    assert_eq!(bay.drawbar_leds(), (36, 72));
}
