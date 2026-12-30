//! Piano panel switches, knobs and pedals change what the player hears
//! (`docs/research/test-coverage-2026-12-29.md`, weak area 4).
//!
//! String Res is left to bean `ns4-v4ea`.

#[path = "support/player.rs"]
mod player;

use nord_core::midi::cc;
use nord_core::morph::LayerId;
use nord_core::piano::{PianoTimbre, VelocityTouch};
use player::*;

#[test]
fn every_piano_control_is_heard() {
    assert_each_is_heard(
        || rig(LayerId::PianoA),
        one_note,
        &[
            ("Octave Shift", |e| e.piano_a.octave_shift = 1),
            ("Soft pedal", |e| control(e, cc::SOFT_PEDAL, 127)),
            ("Layer fader", |e| control(e, cc::PIANO_LAYER_A_LEVEL, 60)),
            ("Volume pedal", |e| control(e, cc::VOLUME, 60)),
        ],
    );
}

#[test]
fn the_piano_timbres_differ() {
    assert_all_differ(
        || rig(LayerId::PianoA),
        one_note,
        &[
            ("Timbre Soft", |e| e.piano_a.timbre = PianoTimbre::Soft),
            ("Timbre Mid", |e| e.piano_a.timbre = PianoTimbre::Mid),
            ("Timbre Bright", |e| e.piano_a.timbre = PianoTimbre::Bright),
            ("Timbre Dyno 1", |e| e.piano_a.timbre = PianoTimbre::Dyno1),
            ("Timbre Dyno 2", |e| e.piano_a.timbre = PianoTimbre::Dyno2),
        ],
    );
}

#[test]
fn the_unison_levels_differ() {
    assert_all_differ(
        || rig(LayerId::PianoA),
        one_note,
        &[
            ("Unison 1", |e| e.piano_a.unison = 1),
            ("Unison 2", |e| e.piano_a.unison = 2),
            ("Unison 3", |e| e.piano_a.unison = 3),
        ],
    );
}

#[test]
fn the_dyn_comp_levels_differ() {
    assert_all_differ(
        || rig(LayerId::PianoA),
        one_note,
        &[
            ("Dyn Comp 1", |e| e.piano_a.dyn_comp = 1),
            ("Dyn Comp 3", |e| e.piano_a.dyn_comp = 3),
        ],
    );
}

#[test]
fn the_touch_curves_differ() {
    assert_all_differ(
        || rig(LayerId::PianoA),
        one_note,
        &[
            ("Touch Light", |e| e.piano_a.touch = VelocityTouch::Light),
            ("Touch Heavy", |e| e.piano_a.touch = VelocityTouch::Heavy),
        ],
    );
}

#[test]
fn soft_release_is_heard_after_the_key_is_let_go() {
    assert_each_is_heard(
        || rig(LayerId::PianoA),
        |e| {
            press(e, 60, 90);
            render(e, 0.5);
            release(e, 60);
            render(e, 0.5)
        },
        &[("Soft Release", |e| e.piano_a.soft_release = true)],
    );
}
