//! Introduction of the manual (p.7): own effects per layer and notes that sustain through a
//! program change. One effect set for both Organ layers is the panel's edit path
//! (`FxEdit`, slot 0 writes chains 0 and 1).

use super::*;
use crate::fx::{Mod1Type, Mod2Type};

/// Half a second of middle C on `layer` alone, with `edit` applied to the effect chain given.
fn render(layer: u8, edit: Option<(usize, bool)>) -> Vec<u32> {
    let mut e = Stage4Engine::new(48_000.0);
    e.scene.scene_1_mask = 1 << layer;
    e.scene.scene_2_mask = 1 << layer;
    if let Some((chain, mod2)) = edit {
        let fx = &mut e.fx_chains[chain];
        if mod2 {
            fx.mod2_type = Mod2Type::Chorus;
            fx.mod2_rate_hz = 3.0;
            fx.mod2_amount = 1.0;
        } else {
            fx.mod1_type = Mod1Type::Tremolo;
            fx.mod1_rate_hz = 8.0;
            fx.mod1_amount = 1.0;
        }
    }
    e.handle_midi(MidiEvent::NoteOn {
        channel: 0,
        note: 60,
        velocity: 100,
    });
    (0..24_000)
        .flat_map(|_| e.render_frame().map(f32::to_bits))
        .collect()
}

#[test]
fn mod_1_and_mod_2_of_a_chain_change_only_its_layer() {
    for layer in 0..7u8 {
        let dry = render(layer, None);
        assert!(
            dry.iter().any(|&s| f32::from_bits(s).abs() > 1e-3),
            "layer {layer} is silent"
        );
        for chain in 0..7 {
            for mod2 in [false, true] {
                let heard = render(layer, Some((chain, mod2))) != dry;
                assert_eq!(
                    heard,
                    chain == usize::from(layer),
                    "layer {layer}, chain {chain}, mod2 {mod2}"
                );
            }
        }
    }
}

#[test]
fn a_held_note_sustains_through_a_program_change() {
    let mut e = Stage4Engine::new(48_000.0);
    e.scene.scene_1_mask = 1 << 4;
    e.scene.scene_2_mask = 1 << 4;
    e.handle_midi(MidiEvent::NoteOn {
        channel: 0,
        note: 60,
        velocity: 100,
    });
    for _ in 0..4_800 {
        e.render_frame();
    }
    let mut prog = crate::cbin::ProgramDecoded::default();
    prog.synth.layer_a.enabled = true;
    // the longest Decay holds the level while the key is down
    prog.synth.layer_a.env_decay_ms = 60_000.0;
    e.apply_program(&prog);
    // a quarter of a second later, well past a release, the key still sounds
    let mut peak = 0.0f32;
    for i in 0..24_000 {
        let out = e.render_frame();
        if i >= 12_000 {
            peak = peak.max(out[0].abs());
        }
    }
    assert!(peak > 1e-3, "peak {peak}");
}
