//! Native side of the `SAMPLES` pitch census against the LLE (`tools/sample_pitch_census.py`):
//! what step and which zone the engine gives each sample voice of a factory program.
//!
//! The LLE harness binds **one** sample to every SAMPLE layer, so the census does the same here:
//! one case per distinct sample of a program, that sample on all its sounding SAMPLE layers. Offline
//! tooling only; the output names vendor sounds and programs, keep it out of the repository (D20).

use crate::sweep_load::{build_engine, PianoCache, SynthCache};
use nord_core::cbin::{ProgramDecoded, ProgramSoundRefs};
use nord_core::engine::Stage4Engine;
use nord_core::midi::MidiEvent;
use nord_core::render_opts::FirmwareOptions;
use nord_core::sinc::pitch_law::{zone_word, SY_FRAME_RATE_HZ};
use nord_core::synth::{SynthLayer, SynthOscMode, SynthSampleSound};
use serde_json::{json, Value};

/// Synth layers in program order.
pub const LAYERS: [char; 3] = ['a', 'b', 'c'];
/// First synth layer bit of the program's scene mask (piano and organ come first).
const SYNTH_A_BIT: u8 = 4;

/// The sample references of the sounding SAMPLE layers of `p` under `mask`, `None` for a layer
/// that is off, in another mode or without a reference.
pub fn sample_refs(p: &ProgramDecoded, refs: &ProgramSoundRefs, mask: u8) -> [Option<String>; 3] {
    let layers = [&p.synth.layer_a, &p.synth.layer_b, &p.synth.layer_c];
    let named = [&refs.synth_a, &refs.synth_b, &refs.synth_c];
    std::array::from_fn(|i| {
        let l = layers[i];
        let sounds = l.enabled && mask & (1 << (SYNTH_A_BIT + i as u8)) != 0;
        (sounds && l.osc_mode == SynthOscMode::Sample)
            .then(|| named[i].clone())
            .flatten()
    })
}

/// The distinct names in `refs`, in layer order.
pub fn distinct(refs: &[Option<String>; 3]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in refs.iter().flatten() {
        if !out.contains(r) {
            out.push(r.clone());
        }
    }
    out
}

/// `stand_in` on every layer that has a reference, the piano references dropped.
pub fn bind_stand_in(refs: &[Option<String>; 3], stand_in: &str) -> ProgramSoundRefs {
    let on = |i: usize| refs[i].is_some().then(|| stand_in.to_string());
    ProgramSoundRefs {
        synth_a: on(0),
        synth_b: on(1),
        synth_c: on(2),
        ..ProgramSoundRefs::default()
    }
}

/// `{word, root, rate}` of every distinct zone pitch word of `sound`: how the census names the zone
/// behind a word the firmware sent.
pub fn zones(sound: &SynthSampleSound) -> Vec<Value> {
    let mut seen = Vec::new();
    let mut out = Vec::new();
    for z in &sound.zones {
        let word = zone_word(i32::from(z.root_key), sound.tuned_rate(z)).to_bits();
        if !seen.contains(&word) {
            seen.push(word);
            out.push(json!({ "word": word, "root": z.root_key, "rate": z.sample_rate }));
        }
    }
    out
}

/// The sample voices of `layer` after a note on: zone root and rate, the pitch word the firmware
/// would send for that zone, and the step per **43,402 Hz** frame.
fn voices(layer: &SynthLayer, engine_rate: f64) -> Vec<Value> {
    layer
        .sample_voice_steps()
        .into_iter()
        .map(|v| {
            let word = zone_word(i32::from(v.root_key), v.tuned_rate_hz);
            json!({
                "zone": v.zone,
                "root": v.root_key,
                "rate": v.rate_hz,
                "word": word.to_bits(),
                "step43": v.step * engine_rate / SY_FRAME_RATE_HZ,
                "kernel": v.kernel,
            })
        })
        .collect()
}

fn layers_of(engine: &Stage4Engine, bound: &ProgramSoundRefs, rate: f64) -> Vec<Value> {
    let layers = [&engine.synth_a, &engine.synth_b, &engine.synth_c];
    let named = [&bound.synth_a, &bound.synth_b, &bound.synth_c];
    layers
        .into_iter()
        .zip(named)
        .zip(LAYERS)
        .filter(|((_, r), _)| r.is_some())
        .map(|((l, _), name)| {
            json!({
                "layer": name,
                "octave": l.octave_offset,
                "cents": l.pitch_cents,
                "unison": l.unison,
                "voices": voices(l, rate),
            })
        })
        .collect()
}

/// Both engines' sample voices for one key: `default` (the default options) and `fw` (the default
/// plus the opt-in `--sample-unison-fw` and `--sample-octave-slots-fw`), each a list of layers.
pub fn case(
    p: &ProgramDecoded,
    bound: &ProgramSoundRefs,
    synths: &SynthCache,
    key: u8,
    velocity: u8,
) -> Value {
    let run = |fw: bool| {
        let opts = FirmwareOptions {
            sample_unison_fw: fw,
            sample_slots_fw: fw,
            ..FirmwareOptions::default()
        };
        let mut engine = build_engine(p, bound, &PianoCache::new(), synths, &opts);
        engine.handle_midi(MidiEvent::NoteOn {
            channel: 0,
            note: key,
            velocity,
        });
        layers_of(&engine, bound, f64::from(crate::sweep_load::FS))
    };
    json!({ "key": key, "velocity": velocity, "default": run(false), "fw": run(true) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::synth::SynthSampleSound;
    use std::sync::Arc;

    fn named(v: [Option<&str>; 3]) -> [Option<String>; 3] {
        v.map(|s| s.map(str::to_string))
    }

    fn program() -> ProgramDecoded {
        let mut p = ProgramDecoded::default();
        for l in [&mut p.synth.layer_a, &mut p.synth.layer_b] {
            l.enabled = true;
            l.osc_mode = SynthOscMode::Sample;
        }
        p.synth.layer_b.octave = 1;
        p.global.scene_1_mask = 0b0111_0000;
        p
    }

    fn refs(a: &str, b: &str, c: &str) -> ProgramSoundRefs {
        ProgramSoundRefs {
            synth_a: Some(a.into()),
            synth_b: Some(b.into()),
            synth_c: Some(c.into()),
            ..ProgramSoundRefs::default()
        }
    }

    #[test]
    fn only_sounding_sample_layers_are_listed_once_each() {
        let p = program();
        let r = refs("one", "one", "off");
        assert_eq!(
            sample_refs(&p, &r, 0b0111_0000),
            named([Some("one"), Some("one"), None])
        );
        assert_eq!(
            sample_refs(&p, &r, 0b0010_0000),
            named([None, Some("one"), None])
        );
        assert_eq!(distinct(&named([Some("one"), Some("one"), None])), ["one"]);
        let bound = bind_stand_in(&named([None, Some("x"), None]), "s");
        assert_eq!((bound.synth_a, bound.synth_b), (None, Some("s".into())));
    }

    #[test]
    fn a_case_holds_both_engines_voices_with_the_layer_octave_in_the_step() {
        let p = program();
        let pcm: Vec<f32> = (0..512).map(|i| (i as f32 / 32.0).sin()).collect();
        let rate = SY_FRAME_RATE_HZ as f32;
        let sound = SynthSampleSound::new_synthetic("s", 60, &pcm, rate, None, 0);
        let synths = SynthCache::from([("s".to_string(), Some(Arc::new(sound)))]);
        let bound = bind_stand_in(&named([Some("x"), Some("x"), None]), "s");
        let v = case(&p, &bound, &synths, 60, 100);
        assert_eq!(v["velocity"], 100);
        let step = |side: &str, layer: usize| {
            v[side][layer]["voices"][0]["step43"]
                .as_f64()
                .expect("a voice")
        };
        let listed = zones(synths["s"].as_deref().expect("loaded"));
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0]["word"], v["fw"][0]["voices"][0]["word"]);
        // Both sides run the firmware pitch (the default); they differ only by the two opt-ins,
        // which a note without Unison or Mono does not touch.
        assert!(
            (step("default", 0) - 1.0).abs() < 3e-3,
            "root key at the SY rate"
        );
        assert!((step("default", 1) - 2.0).abs() < 6e-3, "one octave up");
        assert!(
            step("default", 0) != 1.0,
            "the pitch table's step, not 2^(n/12)"
        );
        assert_eq!(v["default"], v["fw"]);
        assert_eq!(v["fw"][1]["octave"], 1);
        assert_eq!(
            v["default"][0]["voices"][0]["word"],
            zone_word(60, f64::from(rate)).to_bits()
        );
    }
}
