//! A Note On for a key the channel already holds (a lost Note Off, issue #2128): the ARM drops it
//! before the layers, and one Note Off releases the key
//! (`docs/research/repeated-note-on.md`, `tools/arm_note_restrike.py`).

use super::*;
use crate::midi::{cc, MidiEvent};

const LAYERS: [LayerId; 3] = [LayerId::OrganA, LayerId::PianoA, LayerId::SynthA];

fn engine() -> Stage4Engine {
    let mut e = Stage4Engine::new(48_000.0);
    for layer in LAYERS {
        e.scene.scene_1_mask |= 1 << layer as u8;
        e.pedals.sustped[layer as usize] = true;
    }
    e
}

fn on(e: &mut Stage4Engine, note: u8, velocity: u8) {
    e.handle_midi(MidiEvent::NoteOn {
        channel: 0,
        note,
        velocity,
    });
}

fn off(e: &mut Stage4Engine, note: u8) {
    e.handle_midi(MidiEvent::NoteOff {
        channel: 0,
        note,
        velocity: 0,
    });
}

fn control(e: &mut Stage4Engine, controller: u8, value: u8) {
    e.handle_midi(MidiEvent::ControlChange {
        channel: 0,
        controller,
        value,
    });
}

/// Whether the organ, piano and synth layer still sound `note` as a held key.
fn down(e: &Stage4Engine, note: u8) -> [bool; 3] {
    [
        e.organ_a.holds_key(note),
        e.piano_a.ringing_voices(note) > 0,
        e.synth_a
            .active_voices()
            .any(|(_, n, gate, _)| gate && n == note),
    ]
}

fn synth_voices(e: &Stage4Engine) -> usize {
    e.synth_a.active_voices().count()
}

#[test]
fn one_note_off_releases_a_key_struck_again_after_a_lost_note_off() {
    let mut e = engine();
    on(&mut e, 60, 90);
    assert_eq!(down(&e, 60), [true; 3]);
    // the Note Off is lost; the player strikes the key again and lifts it
    on(&mut e, 60, 90);
    off(&mut e, 60);
    assert_eq!(down(&e, 60), [false; 3]);
    assert_eq!(e.note_recipients_for_test(0, 60), 0);
}

#[test]
fn a_repeated_note_on_starts_nothing() {
    let mut e = engine();
    on(&mut e, 60, 90);
    let counts = |e: &Stage4Engine| (synth_voices(e), e.piano_a.active_voice_strokes().len());
    let before = counts(&e);
    on(&mut e, 60, 120);
    assert_eq!(counts(&e), before);
}

#[test]
fn a_repeated_note_on_after_a_transpose_change_leaves_no_note_behind() {
    let mut e = engine();
    on(&mut e, 60, 90);
    e.set_transpose(2);
    on(&mut e, 60, 90);
    assert_eq!(down(&e, 62), [false; 3]);
    off(&mut e, 60);
    assert_eq!(down(&e, 60), [false; 3]);
}

#[test]
fn the_sustain_pedal_still_takes_the_release() {
    let mut e = engine();
    control(&mut e, cc::SUSTAIN_PEDAL, 127);
    on(&mut e, 60, 90);
    on(&mut e, 60, 90);
    off(&mut e, 60);
    assert!(down(&e, 60)[2], "the pedal holds it");
    control(&mut e, cc::SUSTAIN_PEDAL, 0);
    assert_eq!(down(&e, 60), [false; 3]);
}
