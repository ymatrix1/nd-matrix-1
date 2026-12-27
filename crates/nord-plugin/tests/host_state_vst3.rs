//! VST3 project save / reload and automation through the COM ABI: every parameter, and the
//! loaded program, presets and sound bank choices (`library-state`).
#![cfg(feature = "vst3")]

#[path = "support/saved_sound.rs"]
mod saved_sound;
#[path = "support/vst3_host.rs"]
mod vst3_host;

use saved_sound::{loaded_sound, spread};
use vst3::Steinberg::kResultOk;
use vst3::Steinberg::Vst::{IEditControllerTrait, ParameterInfo_::ParameterFlags_};
use vst3_host::Instance;

/// `(id, title)` of every parameter a host can write.
fn parameters(i: &Instance) -> Vec<(u32, String)> {
    let c = i.controller();
    // SAFETY: queries on an initialized controller with a zeroed out parameter.
    unsafe {
        (0..c.getParameterCount())
            .filter_map(|n| {
                let mut p = std::mem::zeroed();
                assert_eq!(c.getParameterInfo(n, &mut p), kResultOk);
                let title: Vec<u16> = p.title.iter().copied().take_while(|&c| c != 0).collect();
                // The constant's type differs per platform.
                #[allow(clippy::unnecessary_cast)]
                let read_only = p.flags & ParameterFlags_::kIsReadOnly as i32;
                (read_only == 0).then(|| (p.id, String::from_utf16_lossy(&title)))
            })
            .collect()
    }
}

fn get(i: &Instance, id: u32) -> f64 {
    // SAFETY: plain query.
    unsafe { i.controller().getParamNormalized(id) }
}

fn set(i: &Instance, id: u32, value: f64) {
    // SAFETY: write on an initialized controller.
    assert_eq!(
        unsafe { i.controller().setParamNormalized(id, value) },
        kResultOk
    );
}

/// Names of the parameters whose values differ, `name: a != b`.
fn differences(a: &Instance, b: &Instance, params: &[(u32, String)]) -> Vec<String> {
    params
        .iter()
        .filter(|(id, _)| (get(a, *id) - get(b, *id)).abs() > 1e-6)
        .map(|(id, name)| format!("{name}: {} != {}", get(a, *id), get(b, *id)))
        .collect()
}

/// Writes a value away from the default to every parameter.
fn move_all(i: &Instance, params: &[(u32, String)]) {
    for (n, (id, _)) in params.iter().enumerate() {
        set(i, *id, spread(n, get(i, *id)));
    }
}

#[test]
fn every_parameter_survives_a_project_save_and_reload() {
    let first = Instance::new();
    let params = parameters(&first);
    assert!(params.len() > 800, "{}", params.len());
    move_all(&first, &params);
    let fresh = Instance::new();
    let moved = differences(&first, &fresh, &params).len();
    assert!(moved > params.len() * 9 / 10, "only {moved} moved");

    let saved = first.save();
    fresh.restore(&saved);
    assert_eq!(differences(&first, &fresh, &params), Vec::<String>::new());
    assert!(fresh.save() == saved, "a second save differs");
}

#[test]
fn every_automated_parameter_reaches_the_plugin_and_the_project() {
    let mut automated = Instance::new();
    let params = parameters(&automated);
    let reference = Instance::new();
    move_all(&reference, &params);
    automated.activate();
    let points = params
        .iter()
        .enumerate()
        .map(|(n, (id, _))| (*id, spread(n, get(&automated, *id))))
        .collect();
    automated.process_with(Vec::new(), points);
    assert_eq!(
        differences(&reference, &automated, &params),
        Vec::<String>::new()
    );
    let fresh = Instance::new();
    fresh.restore(&automated.save());
    assert_eq!(
        differences(&reference, &fresh, &params),
        Vec::<String>::new()
    );
}

#[test]
fn a_loaded_program_and_its_sounds_stay_in_the_project() {
    let library = loaded_sound();
    let mut first = Instance::new();
    let mut state: serde_json::Value = serde_json::from_slice(&first.save()).expect("JSON state");
    state["fields"]["library-state"] = library.clone().into();
    first.restore(&serde_json::to_vec(&state).unwrap());
    // Activation applies the saved sound to the engine; a block runs on it.
    first.activate();
    first.process(Vec::new());

    let second = Instance::new();
    second.restore(&first.save());
    let again: serde_json::Value = serde_json::from_slice(&second.save()).unwrap();
    let sound = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap()["sound"].clone();
    assert_eq!(
        sound(again["fields"]["library-state"].as_str().unwrap()),
        sound(&library)
    );
}
