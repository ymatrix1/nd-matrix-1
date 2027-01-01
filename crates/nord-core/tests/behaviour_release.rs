//! Keys release or ring as they should: alone, under the pedals, with the arpeggiator and across a
//! program change (`docs/research/test-coverage-2026-12-29.md`, weak area 1, bean `ns4-t7wf`).
//!
//! Not here: the undamped top keys of an acoustic piano (bean `ns4-v4ea`).

#[path = "support/player.rs"]
mod player;

use nord_core::cbin::ProgramDecoded;
use nord_core::engine::Stage4Engine;
use nord_core::midi::cc;
use nord_core::morph::LayerId;
use nord_core::organ::OrganModel;
use nord_core::synth::ArpMode;
use player::*;

const PARTS: [LayerId; 3] = [LayerId::OrganA, LayerId::PianoA, LayerId::SynthA];
const KEYS: [u8; 3] = [60, 64, 67];

fn chord(e: &mut Stage4Engine) -> f32 {
    for key in KEYS {
        press(e, key, 90);
    }
    let held = rms(&render(e, 0.5));
    assert!(held > 1e-3, "the held chord is silent: {held}");
    held
}

/// The programs here switch the piano section on, where lifting the pedal is heard: these tests
/// measure the keys, and the pedal's own noise is tested with its model.
fn no_pedal_noise(e: &mut Stage4Engine) {
    e.piano_a.pedal_noise_enabled = false;
    e.piano_b.pedal_noise_enabled = false;
}

fn lift(e: &mut Stage4Engine) {
    for key in KEYS {
        release(e, key);
    }
}

fn assert_silent(e: &mut Stage4Engine, held: f32, what: &str) {
    let db = level_after_db(e, 2.0, held);
    assert!(db < SILENT_DB, "{what}: still {db:.1} dB after release");
}

fn assert_rings(e: &mut Stage4Engine, held: f32, what: &str) {
    let db = level_after_db(e, 0.5, held);
    assert!(db > -30.0, "{what}: only {db:.1} dB");
}

#[test]
fn a_released_key_goes_silent_on_every_engine() {
    for model in [
        OrganModel::B3,
        OrganModel::Vox,
        OrganModel::Farfisa,
        OrganModel::Pipe1,
        OrganModel::Pipe2,
    ] {
        let mut e = rig(LayerId::OrganA);
        e.organ_a.model = model;
        let held = chord(&mut e);
        lift(&mut e);
        assert_silent(&mut e, held, &format!("{model:?}"));
    }
    for part in [LayerId::PianoA, LayerId::SynthA] {
        let mut e = rig(part);
        let held = chord(&mut e);
        lift(&mut e);
        assert_silent(&mut e, held, &format!("{part:?}"));
    }
}

#[test]
fn a_held_key_keeps_sounding() {
    for part in PARTS {
        let mut e = rig(part);
        let held = chord(&mut e);
        assert_rings(&mut e, held, &format!("{part:?}"));
    }
}

#[test]
fn the_sustain_pedal_holds_released_keys_until_it_is_lifted() {
    for part in [LayerId::PianoA, LayerId::SynthA] {
        let mut e = rig(part);
        sustain(&mut e, true);
        let held = chord(&mut e);
        lift(&mut e);
        assert_rings(&mut e, held, &format!("{part:?} under the pedal"));
        sustain(&mut e, false);
        assert_silent(&mut e, held, &format!("{part:?} pedal up"));
    }
}

#[test]
fn the_sostenuto_pedal_holds_only_the_keys_that_were_down() {
    let mut e = rig(LayerId::PianoA);
    let held = chord(&mut e);
    control(&mut e, cc::SOSTENUTO_PEDAL, 127);
    lift(&mut e);
    assert_rings(&mut e, held, "held by sostenuto");
    control(&mut e, cc::SOSTENUTO_PEDAL, 0);
    assert_silent(&mut e, held, "sostenuto up");

    control(&mut e, cc::SOSTENUTO_PEDAL, 127);
    let late = chord(&mut e);
    lift(&mut e);
    assert_silent(&mut e, late, "pressed after the pedal");
}

#[test]
fn all_notes_off_stops_held_keys() {
    for part in PARTS {
        let mut e = rig(part);
        let held = chord(&mut e);
        control(&mut e, cc::ALL_NOTES_OFF, 0);
        assert_silent(&mut e, held, &format!("{part:?}"));
    }
}

#[test]
fn the_arpeggiator_stops_when_the_keys_are_let_go() {
    for mode in [
        ArpMode::Up,
        ArpMode::Down,
        ArpMode::UpDown,
        ArpMode::Random,
        ArpMode::Poly,
        ArpMode::Gate,
    ] {
        let mut e = rig(LayerId::SynthA);
        e.synth_a.arp_mode = mode;
        let held = chord(&mut e);
        lift(&mut e);
        assert_silent(&mut e, held, &format!("arpeggiator {mode:?}"));
    }
}

/// A program with the section of `part` on layer A, or with a different section only.
fn program(part: LayerId, keeps_the_layer: bool) -> ProgramDecoded {
    let target = match (part, keeps_the_layer) {
        (part, true) => part,
        (LayerId::OrganA, false) => LayerId::PianoA,
        (_, false) => LayerId::OrganA,
    };
    let mut p = ProgramDecoded::default();
    p.global.scene_1_mask = 1 << target as u8;
    p.organ.drawbars_a = [8, 6, 8, 4, 0, 0, 0, 0, 0];
    p.organ.layer_a_enabled = target == LayerId::OrganA;
    p.piano.layer_a.enabled = target == LayerId::PianoA;
    p.synth.layer_a.enabled = target == LayerId::SynthA;
    // the longest Decay holds the level while the key is down
    p.synth.layer_a.env_decay_ms = 60_000.0;
    p
}

/// Keys pressed, program changed, keys (and pedal) let go: nothing may be left sounding, whether
/// the change keeps the sounding voices (the default) or cuts them.
#[test]
fn a_key_released_after_a_program_change_goes_silent() {
    for part in PARTS {
        for cut in [false, true] {
            for keeps in [true, false] {
                for pedal in [false, true] {
                    let mut e = rig(part);
                    e.piano_a.cut_on_sound_change = cut;
                    e.synth_a.cut_on_sound_change = cut;
                    sustain(&mut e, pedal);
                    let held = chord(&mut e);
                    e.apply_program(&program(part, keeps));
                    no_pedal_noise(&mut e);
                    let what = format!("{part:?} cut {cut} keeps {keeps} pedal {pedal}");
                    if keeps && !cut {
                        assert_rings(&mut e, held, &what);
                    } else {
                        render(&mut e, 0.2);
                    }
                    lift(&mut e);
                    render(&mut e, 0.2);
                    sustain(&mut e, false);
                    assert_silent(&mut e, held, &what);
                }
            }
        }
    }
}

/// Held keys carried onto, off or between running arpeggiators by a program change.
#[test]
fn keys_carried_onto_or_off_an_arpeggiator_go_silent() {
    for (from, to) in [(false, true), (true, false), (true, true)] {
        for cut in [false, true] {
            for pedal in [false, true] {
                let mut e = rig(LayerId::SynthA);
                e.synth_a.cut_on_sound_change = cut;
                if from {
                    e.synth_a.arp_mode = ArpMode::Up;
                }
                sustain(&mut e, pedal);
                let held = chord(&mut e);
                let mut next = program(LayerId::SynthA, true);
                next.synth.layer_a.arp_enabled = to;
                e.apply_program(&next);
                no_pedal_noise(&mut e);
                assert_eq!(e.synth_a.arp_mode != ArpMode::Off, to);
                render(&mut e, 0.2);
                lift(&mut e);
                render(&mut e, 0.2);
                sustain(&mut e, false);
                let what = format!("arp {from} to {to}, cut {cut}, pedal {pedal}");
                assert_silent(&mut e, held, &what);
            }
        }
    }
}

#[test]
fn kb_hold_keeps_the_arpeggiator_running_until_it_is_switched_off() {
    let mut e = rig(LayerId::SynthA);
    e.synth_a.arp_mode = ArpMode::Up;
    e.synth_a.perf.kb_hold = true;
    let held = chord(&mut e);
    lift(&mut e);
    assert_rings(&mut e, held, "KB Hold on");
    e.synth_a.perf.kb_hold = false;
    assert_silent(&mut e, held, "KB Hold off");
}

#[test]
fn a_sostenuto_note_released_after_a_program_change_goes_silent() {
    for part in [LayerId::PianoA, LayerId::SynthA] {
        let mut e = rig(part);
        let held = chord(&mut e);
        control(&mut e, cc::SOSTENUTO_PEDAL, 127);
        lift(&mut e);
        e.apply_program(&program(part, true));
        render(&mut e, 0.2);
        control(&mut e, cc::SOSTENUTO_PEDAL, 0);
        assert_silent(&mut e, held, &format!("{part:?}"));
    }
}
