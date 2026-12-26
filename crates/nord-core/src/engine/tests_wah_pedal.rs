//! Issue #929: the PED variation of the Mod 1 Wah follows the Control Pedal (CC 11 and the
//! Triple Pedal "Control" function), the program load turns PED on for `kFx1Type` 9, and a user
//! edit of the Mod 1 type hands the chain back from the loaded program's firmware words.

use super::*;
use crate::fx::Mod1Type;
use crate::midi::MidiEvent;

/// Program with a Wah of raw type `raw` in the Synth A FX chain.
fn program(raw: u8) -> crate::cbin::ProgramDecoded {
    let mut prog = crate::cbin::ProgramDecoded::default();
    let fx = &mut prog.synth.fx_a;
    fx.mod1_enabled = true;
    fx.mod1_type_raw = raw;
    fx.mod1_rate = 0.5;
    fx.mod1_amount = 1.0;
    prog
}

fn wah_chain(e: &Stage4Engine) -> &LayerFxChain {
    e.fx_chains
        .iter()
        .find(|c| c.mod1_type == Mod1Type::Wah)
        .expect("the wah chain")
}

fn cc11(e: &mut Stage4Engine, value: u8) {
    e.handle_midi(MidiEvent::ControlChange {
        channel: 0,
        controller: crate::midi::cc::CONTROL_PEDAL,
        value,
    });
}

#[test]
fn the_program_load_turns_ped_on_for_the_pedal_variation_only() {
    for (raw, ped) in [(8, false), (9, true), (6, false)] {
        let mut e = Stage4Engine::new(48_000.0);
        e.apply_program(&program(raw));
        assert_eq!(wah_chain(&e).mod1_ped, ped, "kFx1Type {raw}");
    }
}

#[test]
fn cc11_moves_the_ped_wah_position_and_a_lfo_wah_ignores_it() {
    let mut e = Stage4Engine::new(48_000.0);
    e.apply_program(&program(9));
    cc11(&mut e, 127);
    assert_eq!(wah_chain(&e).mod1_ped_pos, 1.0);
    cc11(&mut e, 0);
    assert_eq!(wah_chain(&e).mod1_ped_pos, 0.0);

    let mut lfo = Stage4Engine::new(48_000.0);
    lfo.apply_program(&program(8));
    let before = wah_chain(&lfo).mod1_ped_pos;
    cc11(&mut lfo, 127);
    assert_eq!(wah_chain(&lfo).mod1_ped_pos, before);
}

#[test]
fn a_pedal_position_set_before_the_load_is_applied_by_the_load() {
    let mut e = Stage4Engine::new(48_000.0);
    cc11(&mut e, 127);
    e.apply_program(&program(9));
    assert_eq!(wah_chain(&e).mod1_ped_pos, 1.0);
}

#[test]
fn the_ped_wah_output_follows_cc11_through_the_engine() {
    let render = |value: u8| {
        let mut e = Stage4Engine::new(48_000.0);
        e.apply_program(&program(9));
        cc11(&mut e, value);
        (0..4_000)
            .map(|i| {
                let x = ((i * 7919) % 2001) as f32 / 1000.0 - 1.0;
                wah_chain_mut(&mut e).process_frame_with_bpm([x, x], 120.0)
            })
            .collect::<Vec<_>>()
    };
    assert_ne!(render(0), render(127), "CC 11 does not move the wah");
}

fn wah_chain_mut(e: &mut Stage4Engine) -> &mut LayerFxChain {
    e.fx_chains
        .iter_mut()
        .find(|c| c.mod1_type == Mod1Type::Wah)
        .expect("the wah chain")
}

#[test]
fn clearing_the_mod1_words_hands_the_chain_to_the_engine_models() {
    let mut e = Stage4Engine::new(48_000.0);
    e.apply_program(&program(9));
    let fx = wah_chain_mut(&mut e);
    assert!(fx.mod1_type_raw.is_some() && fx.mod1_rate_raw.is_some());
    fx.clear_mod1_firmware_words();
    assert!(fx.mod1_type_raw.is_none() && fx.mod1_rate_raw.is_none());
}

#[test]
fn the_triple_pedal_control_function_also_moves_the_ped_wah() {
    let mut e = Stage4Engine::new(48_000.0);
    e.apply_program(&program(9));
    e.set_control_pedal(0.25);
    assert_eq!(wah_chain(&e).mod1_ped_pos, 0.25);
}

#[test]
fn the_ctrl_pedal_indicator_follows_cc11_on_the_global_channel_only() {
    let mut e = Stage4Engine::new(48_000.0);
    cc11(&mut e, 127);
    assert_eq!(e.telemetry().morph[1], 1.0);
    // Issue #929 (c): a CC 11 on another MIDI channel (a Logic track set to channel 2) is not the
    // Control Pedal of the instrument; the plugin has no Global channel parameter yet.
    e.handle_midi(MidiEvent::ControlChange {
        channel: 1,
        controller: crate::midi::cc::CONTROL_PEDAL,
        value: 0,
    });
    assert_eq!(e.telemetry().morph[1], 1.0);
}

#[test]
fn the_triple_pedal_control_path_moves_the_ped_wah() {
    let mut e = Stage4Engine::new(48_000.0);
    e.apply_program(&program(9));
    e.pedals
        .triple
        .set_func(TripleUnit::Tp2, TriplePedal::Left, TripleFunc::Control);
    e.triple_pedal(TripleUnit::Tp2, TriplePedal::Left, 127);
    assert_eq!(wah_chain(&e).mod1_ped_pos, 1.0);
}

#[test]
fn a_section_load_leaves_the_ped_position_of_the_other_chains_alone() {
    let mut e = Stage4Engine::new(48_000.0);
    e.apply_program(&program(9));
    wah_chain_mut(&mut e).mod1_ped_pos = 0.9;
    e.apply_piano_section(&crate::cbin::PianoPresetDecoded::default());
    assert_eq!(wah_chain(&e).mod1_ped_pos, 0.9);
}

#[test]
fn a_single_layer_load_puts_a_new_ped_wah_at_the_pedal_position() {
    let mut e = Stage4Engine::new(48_000.0);
    cc11(&mut e, 127);
    let prog = program(9);
    let single = prog.synth.clone();
    let preset = crate::cbin::SectionPreset::Synth(Box::new(single));
    e.load_section_preset(&preset, Some(crate::morph::LayerId::SynthB));
    assert_eq!(e.fx_chains[5].mod1_ped_pos, 1.0);
}

fn engine_with(flags: &[&str], raw: u8) -> Stage4Engine {
    let args: Vec<String> = flags.iter().map(|f| f.to_string()).collect();
    let mut e = Stage4Engine::new(48_000.0);
    crate::render_opts::FirmwareOptions::from_args(&args)
        .unwrap()
        .apply_to(&mut e);
    e.apply_program(&program(raw));
    e
}

#[test]
fn a_load_rests_a_ped_wah_at_the_rate_knob_and_a_pedal_move_wins() {
    // default: the load writes the pedal value, 0 with no pedal
    assert_eq!(wah_chain(&engine_with(&[], 9)).mod1_ped_pos, 0.0);
    let mut e = engine_with(&["--fx-wah-ped-rest"], 9);
    assert_eq!(wah_chain(&e).mod1_ped_pos, 64.0 / 127.0);
    cc11(&mut e, 0);
    assert_eq!(
        wah_chain(&e).mod1_ped_pos,
        0.0,
        "a pedal at rest still counts"
    );
    // a later load takes the Rate knob again, as the ARM does, until the pedal moves
    e.apply_program(&program(9));
    assert_eq!(wah_chain(&e).mod1_ped_pos, 64.0 / 127.0);
    cc11(&mut e, 127);
    assert_eq!(wah_chain(&e).mod1_ped_pos, 1.0);
}

fn pump_chain(e: &Stage4Engine) -> &LayerFxChain {
    e.fx_chains
        .iter()
        .find(|c| matches!(c.mod1_type_raw, Some(10 | 11)) && c.mod1_amount > 0.0)
        .expect("the pump chain")
}

#[test]
fn cc87_presses_a_ped_pump_only_with_the_switch() {
    let cc87 = |e: &mut Stage4Engine, value| {
        e.handle_midi(MidiEvent::ControlChange {
            channel: 0,
            controller: crate::midi::cc::PUMP_PEDAL,
            value,
        })
    };
    let mut plain = engine_with(&[], 11);
    assert!(!pump_chain(&plain).pedal_pump());
    cc87(&mut plain, 127);
    assert_eq!(plain.pedals.pump_value(), 1.0);

    let mut e = engine_with(&["--fx-pump-ped"], 11);
    assert!(pump_chain(&e).pedal_pump());
    assert_eq!(pump_chain(&e).mod1_ped_pos, 0.0);
    cc87(&mut e, 127);
    assert_eq!(pump_chain(&e).mod1_ped_pos, 1.0);
    cc87(&mut e, 0);
    assert_eq!(pump_chain(&e).mod1_ped_pos, 0.0);
    // the LFO variation keeps running from its rate
    assert!(!pump_chain(&engine_with(&["--fx-pump-ped"], 10)).pedal_pump());
}

#[test]
fn a_ped_pump_ducks_on_the_press_and_not_without_it() {
    let level = |e: &mut Stage4Engine| {
        let fx = e
            .fx_chains
            .iter_mut()
            .find(|c| c.pump_ped_unit)
            .expect("the pump chain");
        (0..4_800)
            .map(|_| fx.process_mod1_for_test(0.5, 0.5)[0])
            .fold(f32::MAX, f32::min)
    };
    let mut e = engine_with(&["--fx-pump-ped"], 11);
    assert!(level(&mut e) > 0.49, "no press, no duck");
    e.set_pump_pedal(1.0);
    assert!(level(&mut e) < 0.25, "the press ducks");
}

#[test]
fn cc87_leaves_a_ped_wah_where_it_was_set() {
    let mut e = engine_with(&[], 9);
    for c in &mut e.fx_chains {
        c.mod1_ped_pos = 0.7;
    }
    e.set_pump_pedal(1.0);
    assert_eq!(wah_chain(&e).mod1_ped_pos, 0.7);
}

#[test]
fn the_switches_work_when_set_after_the_program_load() {
    let opts = |flags: &[&str]| {
        let args: Vec<String> = flags.iter().map(|f| f.to_string()).collect();
        crate::render_opts::FirmwareOptions::from_args(&args).unwrap()
    };
    let mut wah = engine_with(&[], 9);
    opts(&["--fx-wah-ped-rest"]).apply_to(&mut wah);
    assert_eq!(wah_chain(&wah).mod1_ped_pos, 64.0 / 127.0);

    let mut pump = engine_with(&[], 11);
    opts(&["--fx-pump-ped"]).apply_to(&mut pump);
    assert!(pump_chain(&pump).pedal_pump());
    pump.set_pump_pedal(1.0);
    assert_eq!(pump_chain(&pump).mod1_ped_pos, 1.0);
    // a rate edit clears the firmware words; the unit stays a Pump PED
    for c in &mut pump.fx_chains {
        c.clear_mod1_firmware_words();
    }
    assert!(pump.fx_chains.iter().any(|c| c.pedal_pump()));
}

#[test]
fn a_pump_unit_retyped_to_wah_follows_the_control_pedal_only() {
    let mut e = engine_with(&[], 11);
    for c in &mut e.fx_chains {
        if c.pump_ped_unit {
            c.mod1_type = Mod1Type::Wah;
            c.mod1_ped = true;
        }
    }
    cc11(&mut e, 127);
    assert_eq!(wah_chain(&e).mod1_ped_pos, 1.0);
    e.set_pump_pedal(0.0);
    assert_eq!(wah_chain(&e).mod1_ped_pos, 1.0);
}
