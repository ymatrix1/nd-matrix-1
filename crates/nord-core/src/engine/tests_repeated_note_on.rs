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

/// A Note On or Off on the Global channel that arrived on MIDI channel `source` (a host merge).
fn from(e: &mut Stage4Engine, source: u8, velocity: u8) {
    let event = if velocity > 0 {
        MidiEvent::NoteOn {
            channel: 0,
            note: 60,
            velocity,
        }
    } else {
        MidiEvent::NoteOff {
            channel: 0,
            note: 60,
            velocity,
        }
    };
    e.handle_merged_midi(event, source);
}

#[test]
fn a_key_of_two_merged_channels_lasts_until_both_release_it() {
    for (first, second) in [(3, 4), (4, 3)] {
        let mut e = engine();
        from(&mut e, 3, 90);
        from(&mut e, 4, 90);
        from(&mut e, first, 0);
        assert_eq!(down(&e, 60), [true; 3]);
        from(&mut e, first, 0); // a second release of the same channel changes nothing
        from(&mut e, 9, 0); // nor does one of a channel that never pressed
        assert_eq!(down(&e, 60), [true; 3]);
        from(&mut e, second, 0);
        assert_eq!(down(&e, 60), [false; 3]);
    }
}

#[test]
fn a_merged_channel_that_lost_a_note_off_is_cleared_by_its_next_strike() {
    let mut e = engine();
    from(&mut e, 3, 90);
    from(&mut e, 3, 90);
    from(&mut e, 3, 0);
    assert_eq!(down(&e, 60), [false; 3]);
}

#[test]
fn all_notes_off_ends_a_merged_hold_and_leaves_no_source_behind() {
    for controller in [cc::ALL_NOTES_OFF, cc::ALL_SOUND_OFF] {
        let mut e = engine();
        from(&mut e, 3, 90);
        from(&mut e, 4, 90);
        control(&mut e, controller, 0);
        assert_eq!(e.note_recipients_for_test(0, 60), 0);
        from(&mut e, 4, 90);
        from(&mut e, 4, 0);
        assert_eq!(e.note_recipients_for_test(0, 60), 0);
    }
}

#[test]
fn panic_leaves_no_source_behind() {
    let mut e = engine();
    from(&mut e, 3, 90);
    e.panic();
    from(&mut e, 4, 90);
    from(&mut e, 4, 0);
    assert_eq!(down(&e, 60), [false; 3]);
}

/// The host channel gets its own route while a key is held, so its Note Off is no longer moved.
#[test]
fn a_release_that_is_no_longer_merged_still_ends_the_merged_hold() {
    let mut e = engine();
    from(&mut e, 3, 90);
    e.handle_midi(MidiEvent::NoteOff {
        channel: 3,
        note: 60,
        velocity: 0,
    });
    assert_eq!(down(&e, 60), [false; 3]);
}
