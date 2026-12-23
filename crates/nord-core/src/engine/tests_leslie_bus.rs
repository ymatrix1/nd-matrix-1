//! `--leslie-bus firmware`: the firmware Leslie on the `TO ROTARY` bus (`docs/research/leslie-bus.md`).

use super::*;
use crate::render_opts::FirmwareOptions;

fn on() -> FirmwareOptions {
    FirmwareOptions {
        leslie_bus: true,
        ..FirmwareOptions::default()
    }
}

/// A synth layer routed `TO ROTARY` holding one note.
fn routed_synth() -> Stage4Engine {
    let mut e = Stage4Engine::new(48_000.0);
    e.scene.scene_1_mask = 1 << LayerId::SynthA as u8;
    e.fx_chains[LayerId::SynthA as usize].amp_cabinet = AmpCabinet::ToRotary;
    e
}

fn render(mut e: Stage4Engine) -> Vec<[f32; 2]> {
    e.handle_midi(MidiEvent::NoteOn {
        channel: 0,
        note: 60,
        velocity: 100,
    });
    (0..8192).map(|_| e.render_frame()).collect()
}

/// D22 guard: the bus keeps the engine rotary unless asked, whatever `--leslie` says.
#[test]
fn the_default_and_the_organ_switch_leave_the_bus_on_the_engine_rotary() {
    assert!(!FirmwareOptions::default().leslie_bus);
    assert!(!FirmwareOptions::firmware_all().leslie_bus);
    assert!(!FirmwareOptions::legacy_all().leslie_bus);
    let organ_only = FirmwareOptions {
        leslie_firmware: true,
        ..FirmwareOptions::default()
    };
    let mut e = routed_synth();
    organ_only.apply_exact(&mut e);
    assert!(e.organ_a.leslie_fw.is_some() && e.rotary_bus_leslie().is_none());
    on().apply_exact(&mut e);
    assert!(e.rotary_bus_leslie().is_some() && e.organ_a.leslie_fw.is_none());
}

#[test]
fn switching_on_and_off_again_renders_the_default_bit_for_bit() {
    let plain = render(routed_synth());
    let mut e = routed_synth();
    on().apply_exact(&mut e);
    FirmwareOptions::default().apply_exact(&mut e);
    let mut reference = routed_synth();
    FirmwareOptions::default().apply_exact(&mut reference);
    assert_eq!(render(e), render(reference));
    assert!(plain.iter().any(|f| f[0] != 0.0));
}

#[test]
fn the_switch_changes_only_what_the_bus_plays() {
    let mut e = routed_synth();
    FirmwareOptions::default().apply_to(&mut e);
    let engine = render(e);
    let mut e = routed_synth();
    on().apply_to(&mut e);
    let firmware = render(e);
    assert_ne!(engine, firmware);
    assert!(firmware.iter().flatten().all(|x| x.is_finite()));
    assert!(firmware.iter().any(|f| f[0] != f[1]), "stereo cabinet");

    // without a `TO ROTARY` layer the bus is never run
    let dry = |switch: bool| {
        let mut e = routed_synth();
        e.fx_chains[LayerId::SynthA as usize].amp_cabinet = AmpCabinet::Off;
        if switch {
            on().apply_to(&mut e);
        } else {
            FirmwareOptions::default().apply_to(&mut e);
        }
        render(e)
    };
    assert_eq!(dry(true), dry(false));
}

#[test]
fn the_flag_parses_and_is_named_in_the_summary() {
    let args = |v: &str| vec!["--leslie-bus".to_string(), v.to_string()];
    let o = FirmwareOptions::from_args_with_env(&args("firmware"), None).unwrap();
    assert!(o.leslie_bus && !o.leslie_firmware);
    assert!(o.summary().contains("leslie-bus=firmware"));
    let o = FirmwareOptions::from_args_with_env(&args("engine"), None).unwrap();
    assert!(!o.leslie_bus && !o.summary().contains("leslie-bus"));
    assert!(FirmwareOptions::from_args_with_env(&args("both"), None).is_err());
}
