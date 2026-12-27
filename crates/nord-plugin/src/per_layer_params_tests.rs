//! The per-layer Synth tone and KB ZONE parameters against the whole plugin: default sound,
//! loaded programs and restored projects (`synth_tone_params.rs`, `zone_params.rs`).

use crate::params::Stage4Params;
use crate::program_hold::{added_later, Group};
use nih_plug::prelude::Params;
use nord_core::engine::Stage4Engine;
use nord_core::midi::MidiEvent;
use nord_core::morph::LayerId;
use nord_core::synth::FilterModel;
use std::sync::Arc;

fn bound() -> Arc<Stage4Params> {
    let p = Arc::new(Stage4Params::default());
    p.program_hold.bind(&p);
    p
}

fn render(e: &mut Stage4Engine) -> Vec<f32> {
    e.handle_midi(MidiEvent::NoteOn {
        channel: 0,
        note: 60,
        velocity: 100,
    });
    let (mut l, mut r) = (vec![0.0f32; 4096], vec![0.0f32; 4096]);
    e.process_block(&mut l, &mut r);
    l.append(&mut r);
    l
}

#[test]
fn default_parameters_render_as_an_untouched_engine() {
    let p = Stage4Params::default();
    let run = |sync: bool| {
        let mut e = Stage4Engine::new(44_100.0);
        e.scene.scene_1_mask = 0b111_1111;
        if sync {
            p.synth_tone
                .sync_gated(&mut e, crate::program_hold::Gate::OPEN);
            p.zones.sync_gated(&mut e, crate::program_hold::Gate::OPEN);
        }
        render(&mut e)
    };
    let plain = run(false);
    assert!(plain.iter().any(|s| *s != 0.0));
    assert_eq!(plain, run(true));
}

#[test]
fn every_new_parameter_is_marked_as_added_later() {
    let p = Stage4Params::default();
    let new = p
        .param_map()
        .into_iter()
        .filter(|(id, _, _)| added_later(id))
        .count();
    assert_eq!(new, 13 * 3 + 7 + 4);
}

/// What a program leaves in the engine that the new parameters could write.
fn program_values(e: &mut Stage4Engine) {
    e.synth_b.filter_model = FilterModel::HighPass;
    e.synth_b.octave_offset = 2;
    e.set_layer_zone_leds(LayerId::OrganA, 0b0001);
}

fn assert_program_values(e: &Stage4Engine) {
    assert_eq!(e.synth_b.filter_model, FilterModel::HighPass);
    assert_eq!(e.synth_b.octave_offset, 2);
    assert_eq!(e.layer_zone_leds(LayerId::OrganA), 0b0001);
}

#[test]
fn a_loaded_program_keeps_its_values_until_the_host_moves_one() {
    let p = bound();
    let mut e = Stage4Engine::new(44_100.0);
    program_values(&mut e);
    p.program_hold.hold(Group::PROGRAM);
    p.sync_to_engine(&mut e);
    assert_program_values(&e);

    p.program_hold.set_test_value("syntht_octave_2", 0.0);
    p.program_hold.set_test_value("layer_scene_ii", 1.0);
    p.sync_to_engine(&mut e);
    // The moved parameter is written (its stored value: the test hook only fakes the move),
    // the others of the armed groups stay the program's.
    assert_eq!(e.synth_b.octave_offset, 0);
    assert_eq!(e.synth_b.filter_model, FilterModel::HighPass);
    assert_eq!(e.layer_zone_leds(LayerId::OrganA), 0b0001);
}

#[test]
fn a_project_from_before_the_parameters_does_not_arm_them() {
    let p = bound();
    let mut e = Stage4Engine::new(44_100.0);
    program_values(&mut e);
    // Saved armed groups without the moved names (before TD-21).
    p.program_hold.moved_handle().restore(None);
    p.program_hold.hold(Group::PROGRAM);
    p.program_hold
        .arm(Group::SynthLayers.bit() | Group::Layers.bit());
    assert!(p.program_hold.runs(Group::SynthLayers));
    p.sync_to_engine(&mut e);
    assert_program_values(&e);
}
