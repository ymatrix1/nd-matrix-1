//! Run options are not program state: Undo, Redo, recall and paste put stored layers back, and
//! those take over the options the engine has now, not the ones they were captured with.

use super::tests_layer_init_keeps::{assert_same, option_sets, set_all};
use super::*;
use crate::render_opts::FirmwareOptions;

/// The options are set between `store` and `restore`, the order in which a stored layer is stale.
struct Path {
    name: &'static str,
    store: fn(&mut Stage4Engine),
    restore: fn(&mut Stage4Engine),
}

fn swap_in_a_stored_state(e: &mut Stage4Engine) {
    // parked in the clipboard between store and restore
    let Some(clipboard::Clip::Program(mut state)) = e.clipboard.take() else {
        panic!("a stored program");
    };
    e.swap_state(&mut state, StateMask::ALL);
}

const PATHS: &[Path] = &[
    Path {
        name: "recall",
        store: |e| e.copy_program(),
        restore: |e| {
            let Some(clipboard::Clip::Program(state)) = e.clipboard.take() else {
                panic!("a stored program");
            };
            e.apply_state(state);
        },
    },
    Path {
        name: "swap_state (standalone Undo, paste, recall)",
        store: |e| e.copy_program(),
        restore: swap_in_a_stored_state,
    },
    Path {
        name: "undo",
        store: |e| e.begin_undoable(UndoOp::ProgramChange),
        restore: |e| assert!(e.undo().is_some()),
    },
    Path {
        name: "redo",
        store: |e| {
            e.begin_undoable(UndoOp::ProgramChange);
            e.undo();
        },
        restore: |e| assert!(e.redo().is_some()),
    },
    Path {
        name: "undo of Layer Init",
        store: |e| e.layer_init(LayerInitTarget::All),
        restore: |e| assert!(e.undo().is_some()),
    },
    Path {
        name: "program paste",
        store: |e| e.copy_program(),
        restore: |e| e.paste_program().unwrap(),
    },
    Path {
        name: "organ layer paste",
        store: |e| e.copy_layer(LayerId::OrganA),
        restore: |e| e.paste_layer(LayerId::OrganB).unwrap(),
    },
    Path {
        name: "piano layer paste",
        store: |e| e.copy_layer(LayerId::PianoA),
        restore: |e| e.paste_layer(LayerId::PianoB).unwrap(),
    },
    Path {
        name: "synth layer paste",
        store: |e| e.copy_layer(LayerId::SynthA),
        restore: |e| e.paste_layer(LayerId::SynthB).unwrap(),
    },
];

fn check(path: &Path, name: &str, options: &FirmwareOptions) {
    // the reference had the options before anything was stored
    let mut reference = Box::new(Stage4Engine::new(48_000.0));
    set_all(&mut reference, options);
    (path.store)(&mut reference);
    (path.restore)(&mut reference);
    let mut e = Box::new(Stage4Engine::new(48_000.0));
    (path.store)(&mut e);
    set_all(&mut e, options);
    (path.restore)(&mut e);
    let at = |layer: &str| format!("{}, {name}: {layer}", path.name);
    assert_same(&at("Synth A"), &e.synth_a, &reference.synth_a);
    assert_same(&at("Synth B"), &e.synth_b, &reference.synth_b);
    assert_same(&at("Synth C"), &e.synth_c, &reference.synth_c);
    assert_same(&at("Piano A"), &e.piano_a, &reference.piano_a);
    assert_same(&at("Piano B"), &e.piano_b, &reference.piano_b);
    assert_same(&at("Organ A"), &e.organ_a, &reference.organ_a);
    assert_same(&at("Organ B"), &e.organ_b, &reference.organ_b);
    // the program switches are the engine's, outside every stored state
    assert_eq!(
        (e.program_fx_global, e.program_performance),
        (options.program_fx_global, options.program_performance),
        "{}",
        at("program switches")
    );
    // the `TO ROTARY` processor is the engine's, outside every stored state
    assert_eq!(
        e.rotary_bus_leslie().is_some(),
        options.leslie_bus,
        "{}",
        at("rotary bus")
    );
}

#[test]
fn stored_layers_take_over_the_current_run_options() {
    for path in PATHS {
        for (name, options) in option_sets() {
            check(path, name, &options);
        }
    }
}

/// A new `FirmwareOptions` field fails here until an option set of these tests (and of the Layer
/// Init test) turns it away from its default, so a layer switch cannot go unchecked.
#[test]
fn the_option_sets_change_every_field() {
    // top-level `name: value` blocks of the pretty dump
    let fields = |o: &FirmwareOptions| -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for line in format!("{o:#?}").lines().skip(1) {
            if line.starts_with("    ") && !line.starts_with("     ") && line.contains(':') {
                out.push(line.to_string());
            } else if let Some(last) = out.last_mut() {
                last.push_str(line);
            }
        }
        out
    };
    let default = fields(&FirmwareOptions::default());
    let sets: Vec<_> = option_sets().iter().map(|(_, o)| fields(o)).collect();
    let unchanged: Vec<&str> = default
        .iter()
        .enumerate()
        .filter(|(i, field)| sets.iter().all(|s| s[*i] == **field))
        .map(|(_, field)| field.trim())
        .collect();
    assert!(unchanged.is_empty(), "never turned on: {unchanged:#?}");
}

/// A swap moves the sound, not the switches: each position keeps its own.
#[test]
fn layer_swap_leaves_the_run_options_in_place() {
    let mut e = Box::new(Stage4Engine::new(48_000.0));
    e.organ_a.legacy_b3 = true;
    e.piano_a.firmware_slew = true;
    e.synth_a.sample_pitch_fw = false;
    e.organ_a.drawbars[0] = 3;
    e.piano_a.unison = 3;
    e.synth_a.cutoff_hz = 777.0;
    for (a, b) in [
        (LayerId::OrganA, LayerId::OrganB),
        (LayerId::PianoA, LayerId::PianoB),
        (LayerId::SynthA, LayerId::SynthB),
    ] {
        e.swap_layers(a, b).unwrap();
    }
    assert_eq!(e.organ_b.drawbars[0], 3);
    assert_eq!(e.piano_b.unison, 3);
    assert_eq!(e.synth_b.cutoff_hz, 777.0);
    assert!(e.organ_a.legacy_b3 && !e.organ_b.legacy_b3);
    assert!(e.piano_a.firmware_slew && !e.piano_b.firmware_slew);
    assert!(!e.synth_a.sample_pitch_fw && e.synth_b.sample_pitch_fw);
}

/// Rotary mic and stop angle edits of the panel, and the plugin's crosstalk and detuned copies,
/// are sound edits, not run options: a stored layer brings its own back and Layer Init resets them.
#[test]
fn organ_sound_edits_travel_with_the_stored_layer() {
    let edits = |o: &OrganLayer| {
        (
            o.rotary_close_mic,
            o.rotary_mic_angle_deg,
            o.rotary_stop_angle,
            o.detuned_copies,
            o.crosstalk_level,
        )
    };
    let set = |e: &mut Stage4Engine| {
        for o in [&mut e.organ_a, &mut e.organ_b] {
            o.rotary_close_mic = true;
            o.rotary_mic_angle_deg = 33.0;
            o.rotary_stop_angle = 3;
            o.detuned_copies = true;
            o.crosstalk_level = 0.25;
        }
    };
    let fresh = edits(&OrganLayer::new(48_000.0));
    for path in PATHS {
        // Layer paste takes A to B, so the stored side of every path is the edited one.
        let mut e = Box::new(Stage4Engine::new(48_000.0));
        set(&mut e);
        let stored = edits(&e.organ_a);
        assert_ne!(stored, fresh);
        // these two store the state after or without the edits, see below
        if matches!(path.name, "redo" | "undo of Layer Init") {
            continue;
        }
        (path.store)(&mut e);
        for o in [&mut e.organ_a, &mut e.organ_b] {
            **o = OrganLayer::new(48_000.0);
        }
        (path.restore)(&mut e);
        if path.name.ends_with("layer paste") {
            let want = if path.name.starts_with("organ") {
                stored
            } else {
                fresh
            };
            assert_eq!(edits(&e.organ_b), want, "{}", path.name);
        } else {
            assert_eq!(edits(&e.organ_a), stored, "{}", path.name);
        }
    }
    let mut e = Box::new(Stage4Engine::new(48_000.0));
    set(&mut e);
    e.layer_init(LayerInitTarget::OrganAb);
    assert_eq!(edits(&e.organ_a), fresh, "Layer Init");
    e.undo();
    assert_ne!(edits(&e.organ_a), fresh, "undo of Layer Init");
}
