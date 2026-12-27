//! The Triple Pedal behaviours of the video audit (`docs/research/triple-pedal-video-audit.md`),
//! driven the way the app gets them: `CC67` is the Left pedal, `CC66` the Middle, `CC64` the Right.

use super::pedals::*;
use super::*;
use crate::synth::VibratoMode;

const LEFT: u8 = cc::SOFT_PEDAL;
const MIDDLE: u8 = cc::SOSTENUTO_PEDAL;

fn pedal(e: &mut Stage4Engine, controller: u8, value: u8) {
    e.handle_midi(MidiEvent::ControlChange {
        channel: 0,
        controller,
        value,
    });
}

fn press(e: &mut Stage4Engine, controller: u8) {
    pedal(e, controller, 127);
    pedal(e, controller, 0);
}

fn engine(left: TripleFunc, middle: TripleFunc) -> Stage4Engine {
    let mut e = Stage4Engine::new(48_000.0);
    let t = &mut e.pedals.triple;
    t.set_func(TripleUnit::Tp2, TriplePedal::Left, left);
    t.set_func(TripleUnit::Tp2, TriplePedal::Middle, middle);
    e
}

#[test]
fn layer_scene_toggle_and_rotor_hold_from_the_midi_pedals() {
    let mut e = engine(TripleFunc::LayerSceneToggle, TripleFunc::RotorHold);
    press(&mut e, LEFT);
    assert!(e.scene.scene_2_active);
    press(&mut e, LEFT);
    assert!(!e.scene.scene_2_active);
    pedal(&mut e, MIDDLE, 127);
    assert_eq!(e.organ_a.rotary_speed, RotarySpeed::Fast);
    pedal(&mut e, MIDDLE, 0);
    assert_eq!(e.organ_a.rotary_speed, RotarySpeed::Slow);
}

#[test]
fn program_steps_and_tap_tempo_from_the_midi_pedals() {
    let mut e = engine(TripleFunc::ProgramDown, TripleFunc::ProgramUp);
    press(&mut e, MIDDLE);
    press(&mut e, MIDDLE);
    press(&mut e, LEFT);
    assert_eq!(e.pedals.take_program_step(), 1);

    let mut e = engine(TripleFunc::MstClkTap, TripleFunc::Sostenuto);
    e.master_clock.bpm = 90.0;
    for _ in 0..4 {
        press(&mut e, LEFT);
        for _ in 0..24_000 {
            e.render_frame();
        }
    }
    assert!((e.master_clock.bpm - 120.0).abs() < 0.5);
}

#[test]
fn sustain_rotor_hold_sustains_and_speeds_the_rotor() {
    let mut e = Stage4Engine::new(48_000.0);
    e.pedals.right_pedal = RightPedal::SusRotorHold;
    pedal(&mut e, cc::SUSTAIN_PEDAL, 127);
    assert_eq!(e.organ_a.rotary_speed, RotarySpeed::Fast);
    assert!(e.piano_a.damper_pedal_down, "it still sustains");
    pedal(&mut e, cc::SUSTAIN_PEDAL, 0);
    assert_eq!(e.organ_a.rotary_speed, RotarySpeed::Slow);
    assert!(!e.piano_a.damper_pedal_down);
}

#[test]
fn the_synth_vibrato_pedal_is_heard_in_ped_mode() {
    let render = |down: bool| {
        let mut e = engine(TripleFunc::SynthVibrato, TripleFunc::Sostenuto);
        e.scene.scene_1_mask = 1 << LayerId::SynthA as u8;
        e.synth_a.vibrato_mode = VibratoMode::Pedal;
        e.synth_a.vibrato_depth_cents = 50.0;
        e.synth_a.vibrato_rate_hz = 6.0;
        if down {
            pedal(&mut e, LEFT, 127);
        }
        e.handle_midi(MidiEvent::NoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
        });
        (0..24_000).map(|_| e.render_frame()).collect::<Vec<_>>()
    };
    let (up, down) = (render(false), render(true));
    assert!(up.iter().any(|f| f[0].abs() > 1e-4));
    assert!(up != down, "the pedal brings the vibrato in");
}

#[test]
fn the_soft_pedal_lowers_a_piano_note() {
    let energy = |soft: bool| {
        let mut e = Stage4Engine::new(48_000.0);
        e.scene.scene_1_mask = 1 << LayerId::PianoA as u8;
        if soft {
            pedal(&mut e, LEFT, 127);
        }
        e.handle_midi(MidiEvent::NoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
        });
        (0..24_000)
            .map(|_| f64::from(e.render_frame()[0]).powi(2))
            .sum::<f64>()
    };
    let (open, soft) = (energy(false), energy(true));
    assert!(soft > 0.0 && soft < 0.9 * open, "soft {soft}, open {open}");
}

#[test]
fn sostenuto_holds_only_the_keys_down_at_the_press() {
    let mut e = Stage4Engine::new(48_000.0);
    e.scene.scene_1_mask = 1 << LayerId::PianoA as u8;
    e.piano_a.pedal_noise_enabled = false;
    let note = |e: &mut Stage4Engine, note, on: bool| {
        e.handle_midi(if on {
            MidiEvent::NoteOn {
                channel: 0,
                note,
                velocity: 100,
            }
        } else {
            MidiEvent::NoteOff {
                channel: 0,
                note,
                velocity: 0,
            }
        });
    };
    let tail = |e: &mut Stage4Engine| {
        for _ in 0..48_000 {
            e.render_frame();
        }
        (0..4_800)
            .map(|_| f64::from(e.render_frame()[0]).powi(2))
            .sum::<f64>()
    };
    note(&mut e, 48, true);
    pedal(&mut e, MIDDLE, 127);
    note(&mut e, 48, false);
    let held = tail(&mut e);
    let mut e2 = Stage4Engine::new(48_000.0);
    e2.scene.scene_1_mask = 1 << LayerId::PianoA as u8;
    e2.piano_a.pedal_noise_enabled = false;
    pedal(&mut e2, MIDDLE, 127);
    note(&mut e2, 48, true);
    note(&mut e2, 48, false);
    let after = tail(&mut e2);
    assert!(held > 100.0 * after, "held {held}, struck after {after}");
}
