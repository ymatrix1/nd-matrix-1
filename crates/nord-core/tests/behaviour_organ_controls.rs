//! Organ drawbars, switches and pedals change what the player hears
//! (`docs/research/test-coverage-2026-12-29.md`, weak area 4).

#[path = "support/player.rs"]
mod player;

use nord_core::engine::Stage4Engine;
use nord_core::midi::cc;
use nord_core::morph::LayerId;
use nord_core::organ::{OrganModel, ScannerMode};
use player::*;

fn organ() -> Stage4Engine {
    rig(LayerId::OrganA)
}

#[test]
fn every_b3_control_is_heard() {
    assert_each_is_heard(
        organ,
        one_note,
        &[
            ("Drawbar 16'", |e| control(e, cc::DRAWBAR_1_16, 0)),
            ("Drawbar 5 1/3'", |e| control(e, cc::DRAWBAR_1_16 + 1, 0)),
            ("Drawbar 8'", |e| control(e, cc::DRAWBAR_1_16 + 2, 0)),
            ("Drawbar 4'", |e| control(e, cc::DRAWBAR_1_16 + 3, 0)),
            ("Drawbar 2 2/3'", |e| control(e, cc::DRAWBAR_1_16 + 4, 127)),
            ("Drawbar 2'", |e| control(e, cc::DRAWBAR_1_16 + 5, 127)),
            ("Drawbar 1 3/5'", |e| control(e, cc::DRAWBAR_1_16 + 6, 127)),
            ("Drawbar 1 1/3'", |e| control(e, cc::DRAWBAR_1_16 + 7, 127)),
            ("Drawbar 1'", |e| control(e, cc::DRAWBAR_9_1, 127)),
            ("Percussion", |e| e.organ_a.percussion_enabled = true),
            ("Vibrato C3", |e| e.organ_a.scanner_mode = ScannerMode::C3),
            ("Rotary on", |e| e.organ_a.rotary_enabled = true),
            ("Octave Shift", |e| e.organ_a.octave_shift = 1),
            ("Swell pedal", |e| control(e, cc::ORGAN_SWELL, 40)),
            ("Layer fader", |e| control(e, cc::ORGAN_LAYER_A_LEVEL, 60)),
        ],
    );
}

/// Pipe 2 is not compared with Pipe 1: its wave comes from the OS update file, and without one it
/// plays the wave of Pipe 1 (`organ/pipe2_wave.rs`).
#[test]
fn the_organ_models_differ() {
    assert_all_differ(
        organ,
        one_note,
        &[
            ("Model Vox", |e| e.organ_a.model = OrganModel::Vox),
            ("Model Farf", |e| e.organ_a.model = OrganModel::Farfisa),
            ("Model Pipe 1", |e| e.organ_a.model = OrganModel::Pipe1),
        ],
    );
}

#[test]
fn the_percussion_switches_are_heard() {
    assert_each_is_heard(
        || {
            let mut e = organ();
            e.organ_a.drawbars = [0, 0, 6, 0, 0, 0, 0, 0, 0];
            e.organ_a.percussion_enabled = true;
            e
        },
        one_note,
        &[
            ("Percussion harmonic", |e| {
                e.organ_a.percussion_third_harmonic ^= true
            }),
            ("Percussion decay", |e| {
                e.organ_a.percussion_fast_decay ^= true
            }),
            ("Percussion volume", |e| e.organ_a.percussion_soft ^= true),
        ],
    );
}

#[test]
fn the_rotor_speed_control_is_heard() {
    assert_each_is_heard(
        || {
            let mut e = organ();
            e.organ_a.rotary_enabled = true;
            control(&mut e, cc::ROTARY_SPEED, 0);
            e
        },
        |e| {
            press(e, 72, 90);
            render(e, 3.0)
        },
        &[("Rotor fast", |e| control(e, cc::ROTARY_SPEED, 127))],
    );
}
