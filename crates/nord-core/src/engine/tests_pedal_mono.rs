//! A Mono synth layer under the sustain and sostenuto pedals, as the booted firmware releases it
//! (`docs/research/synth-voice-mode.md` section 5).

use super::{LayerId, LayerInitTarget, Stage4Engine};
use crate::midi::MidiEvent;
use crate::synth::NotePriority;

const SUSTAIN: u8 = 64;
const SOSTENUTO: u8 = 66;

enum Step {
    On(u8),
    Off(u8),
    Cc(u8, u8),
}
use Step::{Cc, Off, On};

/// Gated notes of Synth A after `steps` on a Mono layer with `priority`.
fn gated_after(switch: bool, priority: NotePriority, steps: &[Step]) -> Vec<u8> {
    let mut e = Stage4Engine::new(48_000.0);
    e.layer_init(LayerInitTarget::SynthA);
    e.pedals.sustped[LayerId::SynthA as usize] = true;
    e.firmware_sustain_hold = switch;
    e.synth_a.mono = true;
    e.synth_a.note_priority = priority;
    for step in steps {
        let channel = 0;
        e.handle_midi(match *step {
            On(note) => MidiEvent::NoteOn {
                channel,
                note,
                velocity: 90,
            },
            Off(note) => MidiEvent::NoteOff {
                channel,
                note,
                velocity: 0,
            },
            Cc(controller, value) => MidiEvent::ControlChange {
                channel,
                controller,
                value,
            },
        });
    }
    e.synth_a
        .active_voices()
        .filter(|&(_, _, gate, _)| gate)
        .map(|(_, note, _, _)| note)
        .collect()
}

/// 60 sounds over a held 67 and is released under the pedal positions `down`, then pedal up.
fn lifted(switch: bool, priority: NotePriority, down: &[u8]) -> Vec<u8> {
    let mut steps = vec![On(67), On(60), Cc(SUSTAIN, down[0]), Off(60)];
    steps.extend(down[1..].iter().map(|&v| Cc(SUSTAIN, v)));
    steps.push(Cc(SUSTAIN, 0));
    gated_after(switch, priority, &steps)
}

#[test]
fn a_full_pedal_lift_releases_a_priority_off_voice_without_returning() {
    assert_eq!(lifted(true, NotePriority::Off, &[127]), [0_u8; 0]);
    assert_eq!(lifted(true, NotePriority::Off, &[64, 127]), [0_u8; 0]);
}

#[test]
fn a_half_pedal_lift_and_low_priority_return_to_the_held_key() {
    assert_eq!(lifted(true, NotePriority::Off, &[64]), [67]);
    assert_eq!(lifted(true, NotePriority::Off, &[127, 64]), [67]);
    assert_eq!(lifted(true, NotePriority::Lo, &[127]), [67]);
}

#[test]
fn without_the_switch_the_full_pedal_lift_still_returns() {
    assert_eq!(lifted(false, NotePriority::Off, &[127]), [67]);
}

#[test]
fn the_held_key_stays_known_after_the_voice_was_released() {
    let steps = [
        On(67),
        On(60),
        Cc(SUSTAIN, 127),
        Off(60),
        Cc(SUSTAIN, 0),
        On(72),
        Off(72),
    ];
    assert_eq!(gated_after(true, NotePriority::Off, &steps), [67]);
}

#[test]
fn a_sounding_key_still_down_keeps_sounding_at_the_lift() {
    let steps = [On(67), On(60), Cc(SUSTAIN, 127), Off(67), Cc(SUSTAIN, 0)];
    assert_eq!(gated_after(true, NotePriority::Off, &steps), [60]);
}

#[test]
fn a_sostenuto_release_returns_to_the_held_key() {
    let steps = [
        On(67),
        On(60),
        Cc(SOSTENUTO, 127),
        Off(60),
        Cc(SOSTENUTO, 0),
    ];
    assert_eq!(gated_after(true, NotePriority::Off, &steps), [67]);
}

#[test]
fn a_pedal_held_key_still_takes_part_in_low_priority() {
    let mut steps = vec![Cc(SUSTAIN, 127), On(60), Off(60), On(72)];
    assert_eq!(gated_after(true, NotePriority::Lo, &steps), [60]);
    steps.push(Cc(SUSTAIN, 0));
    assert_eq!(gated_after(true, NotePriority::Lo, &steps), [72]);
}

#[test]
fn releasing_a_latched_sostenuto_counts_as_a_full_lift() {
    // Sostenuto pressed on a full pedal, before or after the sounding key is released.
    for latch_first in [true, false] {
        let mut steps = vec![On(67), On(60), Cc(SUSTAIN, 127)];
        let (latch, release) = (Cc(SOSTENUTO, 127), Off(60));
        steps.extend(if latch_first {
            [latch, release]
        } else {
            [release, latch]
        });
        steps.push(Cc(SUSTAIN, 0));
        assert_eq!(gated_after(true, NotePriority::Off, &steps), [60]);
        steps.push(Cc(SOSTENUTO, 0));
        assert_eq!(gated_after(true, NotePriority::Off, &steps), [0_u8; 0]);
    }
}

#[test]
fn a_full_lift_releases_even_over_a_sostenuto_held_key() {
    let steps = [
        On(67),
        Cc(SOSTENUTO, 127),
        Off(67),
        On(60),
        Cc(SUSTAIN, 127),
        Off(60),
        Cc(SUSTAIN, 0),
    ];
    assert_eq!(gated_after(true, NotePriority::Off, &steps), [0_u8; 0]);
}

#[test]
fn a_latch_still_counts_as_full_after_the_pedal_leaves_full() {
    let steps = [
        On(67),
        On(60),
        Cc(SUSTAIN, 127),
        Cc(SOSTENUTO, 127),
        Cc(SUSTAIN, 64),
        Off(60),
        Cc(SUSTAIN, 0),
        Cc(SOSTENUTO, 0),
    ];
    assert_eq!(gated_after(true, NotePriority::Off, &steps), [0_u8; 0]);
}
