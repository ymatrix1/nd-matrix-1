//! The plugin's engine takes the same firmware defaults as the standalone app.
//!
//! Before this, the plugin ran a raw `Stage4Engine` until a firmware switch was moved, so a program
//! whose section is on with no stored layer (D73) lost that section's layer A in a DAW only.

use crate::loader::LoadJob;
use crate::NdMatrix1Plugin;
use nord_core::cbin::ProgramDecoded;
use nord_core::engine::{FirmwareRouting, Stage4Engine};
use nord_core::morph::LayerId;
use nord_gui::audio::{standalone_engine, standalone_options};

/// All three sections on, scene I storing only Synth B: the firmware also plays Organ A and
/// Piano A.
fn program() -> ProgramDecoded {
    let mut prog = ProgramDecoded::default();
    prog.global.section_enable_i = 0b111;
    prog.global.scene_1_mask = 1 << LayerId::SynthB as u8;
    prog
}

fn standalone() -> Stage4Engine {
    let mut engine = standalone_engine(48_000.0);
    standalone_options(&["nd-matrix-1".to_string()])
        .unwrap()
        .apply_exact(&mut engine);
    engine.apply_program(&program());
    engine
}

fn loaded_plugin() -> NdMatrix1Plugin {
    let mut plugin = NdMatrix1Plugin::default();
    plugin
        .load_tx
        .push(LoadJob::Program(Box::new(program())))
        .unwrap();
    plugin.drain_loads();
    plugin
}

#[test]
fn a_loaded_program_has_the_standalone_layer_masks() {
    let plugin = loaded_plugin();
    let app = standalone();
    assert_eq!(plugin.engine.firmware_routing(), FirmwareRouting::On);
    assert_eq!(plugin.engine.scene.scene_1_mask, app.scene.scene_1_mask);
    for layer in [LayerId::OrganA, LayerId::PianoA, LayerId::SynthB] {
        assert!(plugin.engine.scene.is_layer_active(layer), "{layer:?}");
    }
}

#[test]
fn a_rebuilt_engine_keeps_the_firmware_defaults() {
    let mut plugin = loaded_plugin();
    plugin.rebuild_engine();
    assert_eq!(plugin.engine.firmware_routing(), FirmwareRouting::On);
    assert_eq!(
        plugin.engine.scene.scene_1_mask,
        standalone().scene.scene_1_mask
    );
}

/// The switches that are on only with a readable OS update file.
fn file_backed(engine: &Stage4Engine) -> Vec<bool> {
    let organs = [&engine.organ_a, &engine.organ_b].map(|o| {
        [
            o.b3_wheel_law_loaded(),
            o.b3_key_weights_loaded(),
            o.b3_percussion_weights_loaded(),
            o.pipe2_wave_loaded(),
            o.pipe_steps_loaded(),
            o.b3_scanner_only_on(),
        ]
    });
    let synths = [&engine.synth_a, &engine.synth_b, &engine.synth_c]
        .map(|s| [s.stage_unison, s.sample_voice_eq_loaded()]);
    organs
        .into_iter()
        .flatten()
        .chain(synths.into_iter().flatten())
        .collect()
}

#[test]
fn the_file_backed_switches_match_the_standalone() {
    if std::env::var_os("NS4_WAVE_TABLES").is_none() {
        nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
        return;
    }
    let want = file_backed(&standalone());
    assert!(want.contains(&true), "the file turned nothing on");
    let mut plugin = loaded_plugin();
    assert_eq!(file_backed(&plugin.engine), want, "first engine");
    plugin.rebuild_engine();
    assert_eq!(file_backed(&plugin.engine), want, "rebuilt engine");
}
