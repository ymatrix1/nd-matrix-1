//! CLAP project save / reload and automation through the C ABI: every parameter, and the loaded
//! program, presets and sound bank choices (`library-state`). `clap-validator` stops its own
//! round trip at a missing `params.rescan` call in nih-plug (`docs/HOST_COMPATIBILITY.md` 7.4),
//! so the values are compared here.

#[path = "support/clap_host.rs"]
mod clap_host;
#[path = "support/saved_sound.rs"]
mod saved_sound;

use clap_host::{Instance, Param};
use clap_sys::ext::params::{CLAP_PARAM_IS_READONLY, CLAP_PARAM_IS_STEPPED};
use saved_sound::{loaded_sound, spread};

fn parameters(i: &Instance) -> Vec<Param> {
    let mut all = i.parameters();
    all.retain(|p| p.flags & CLAP_PARAM_IS_READONLY == 0);
    all
}

/// A value away from the current one for every parameter.
fn moved(i: &Instance, params: &[Param]) -> Vec<(u32, f64)> {
    params
        .iter()
        .enumerate()
        .map(|(n, p)| {
            let range = p.max - p.min;
            let v = p.min + range * spread(n, (i.value(p.id) - p.min) / range);
            let v = if p.flags & CLAP_PARAM_IS_STEPPED != 0 {
                v.round()
            } else {
                v
            };
            (p.id, v)
        })
        .collect()
}

fn differences(a: &Instance, b: &Instance, params: &[Param]) -> Vec<String> {
    params
        .iter()
        .filter(|p| (a.value(p.id) - b.value(p.id)).abs() > 1e-5 * (p.max - p.min))
        .map(|p| format!("{}: {} != {}", p.name, a.value(p.id), b.value(p.id)))
        .collect()
}

#[test]
fn every_parameter_survives_a_project_save_and_reload() {
    let first = Instance::new();
    let params = parameters(&first);
    assert!(params.len() > 800, "{}", params.len());
    first.flush(&moved(&first, &params));
    let fresh = Instance::new();
    let changed = differences(&first, &fresh, &params).len();
    assert!(changed > params.len() * 9 / 10, "only {changed} moved");

    let saved = first.save();
    fresh.load(&saved);
    assert_eq!(differences(&first, &fresh, &params), Vec::<String>::new());
    assert!(fresh.save() == saved, "a second save differs");
}

#[test]
fn every_automated_parameter_reaches_the_plugin_and_the_project() {
    let mut automated = Instance::new();
    let params = parameters(&automated);
    let reference = Instance::new();
    let values = moved(&reference, &params);
    reference.flush(&values);
    automated.activate();
    automated.process(&values);
    assert_eq!(
        differences(&reference, &automated, &params),
        Vec::<String>::new()
    );
    let fresh = Instance::new();
    fresh.load(&automated.save());
    assert_eq!(
        differences(&reference, &fresh, &params),
        Vec::<String>::new()
    );
}

/// The state after the 8 byte length the CLAP wrapper writes in front of it.
fn json(state: &[u8]) -> serde_json::Value {
    serde_json::from_slice(&state[8..]).expect("JSON state")
}

#[test]
fn a_loaded_program_and_its_sounds_stay_in_the_project() {
    let library = loaded_sound();
    let mut first = Instance::new();
    let mut state = json(&first.save());
    state["fields"]["library-state"] = library.clone().into();
    let body = serde_json::to_vec(&state).unwrap();
    let mut bytes = (body.len() as u64).to_le_bytes().to_vec();
    bytes.extend(body);
    first.load(&bytes);
    first.activate();
    first.process(&[]);

    let second = Instance::new();
    second.load(&first.save());
    let again = json(&second.save());
    let sound = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap()["sound"].clone();
    assert_eq!(
        sound(again["fields"]["library-state"].as_str().unwrap()),
        sound(&library)
    );
}
