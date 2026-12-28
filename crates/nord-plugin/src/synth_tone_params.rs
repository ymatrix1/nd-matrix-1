//! Per-layer Synth Octave, Osc Env Attack / Decay, Detune, Filter Model (Phase 6b B9a,
//! `ns4-4w9l`), the filter envelope with its velocity switch, the Mod release and the Osc Env and
//! Amp velocity settings (manual p.28-33).
//!
//! IDs are additive: `syntht_<name>_1..3` for Synth A, B and C. Defaults equal
//! `SynthLayer::new`, so an untouched host leaves sounds unchanged. The group is the
//! `SynthLayers` hold group; the parameters are marked as added later
//! (`program_hold::added_later`), so a project saved before them cannot arm them.

use crate::program_hold::Gate;
use crate::synth_params::SYNTH_LAYERS;
use nih_plug::prelude::*;
use nord_core::engine::Stage4Engine;
use nord_core::synth::FilterModel;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

/// Host order of `syntht_filter_model` (the firmware filter type order). Append only.
pub const FILTER_MODELS: [FilterModel; 5] = [
    FilterModel::Lp12,
    FilterModel::Lp24,
    FilterModel::Ladder24,
    FilterModel::BandPass,
    FilterModel::HighPass,
];

/// Host index of `m`.
pub fn filter_model_index(m: FilterModel) -> i32 {
    FILTER_MODELS.iter().position(|x| *x == m).unwrap_or(0) as i32
}

/// Filter model of host index `i`, clamped to the list.
pub fn filter_model_from_index(i: i32) -> FilterModel {
    FILTER_MODELS[i.clamp(0, FILTER_MODELS.len() as i32 - 1) as usize]
}

/// Name the host shows, as on the panel's filter chips.
fn filter_model_name(m: FilterModel) -> &'static str {
    match m {
        FilterModel::Lp12 => "LP12",
        FilterModel::Lp24 => "LP24",
        FilterModel::Ladder24 => "Ladder",
        FilterModel::BandPass => "BP",
        FilterModel::HighPass => "HP",
    }
}

/// Parameters of one synth layer.
#[derive(Params)]
pub struct SynthToneParams {
    /// OCTAVE SHIFT, -3..=3 (the engine clamp; the panel buttons stop at 2).
    #[id = "octave"]
    pub octave: IntParam,
    /// Oscillator (Mod) envelope attack in seconds. ASSUMED range: the engine guard
    /// 0.5 ms..60 s; the default is `SynthLayer::new`.
    #[id = "osc_env_attack"]
    pub osc_env_attack: FloatParam,
    /// Oscillator (Mod) envelope decay in seconds, same range as the attack.
    #[id = "osc_env_decay"]
    pub osc_env_decay: FloatParam,
    /// Super Saw / unison detune 0..1; default is `SynthLayer::new` (ASSUMED there).
    #[id = "detune"]
    pub detune: FloatParam,
    /// Filter type, index into [`FILTER_MODELS`]; default Ladder24 as `SynthLayer::new`.
    #[id = "filter_model"]
    pub filter_model: IntParam,
    /// Last `filter_model` value the sync wrote; not a parameter and not saved. A program of the
    /// LP+HP type loads with `FilterModel::Lp12`, so only the change shows a host picked LP12.
    seen_filter_model: AtomicI32,
    /// Last `filter_on` value the sync saw, to tell a return to Follow from a resting one.
    seen_filter_on: AtomicI32,
    /// Filter envelope attack in seconds, same range as the Osc Env times.
    #[id = "filter_env_attack"]
    pub filter_env_attack: FloatParam,
    /// Filter envelope decay in seconds.
    #[id = "filter_env_decay"]
    pub filter_env_decay: FloatParam,
    /// Filter envelope release in seconds.
    #[id = "filter_env_release"]
    pub filter_env_release: FloatParam,
    /// Velocity scales the filter envelope.
    #[id = "filter_env_velocity"]
    pub filter_env_velocity: BoolParam,
    /// Oscillator (Mod) envelope release in seconds.
    #[id = "osc_env_release"]
    pub osc_env_release: FloatParam,
    /// Velocity scales the oscillator envelope amount.
    #[id = "osc_env_velocity"]
    pub osc_env_velocity: BoolParam,
    /// Amp velocity setting, 0 off.
    #[id = "amp_velocity"]
    pub amp_velocity: IntParam,
    /// Arpeggiator direction: Up, Down, Up/Down, Random.
    #[id = "arp_direction"]
    pub arp_direction: IntParam,
    /// Filter ON button: 0 follows the program or preset, 1 off, 2 on.
    #[id = "filter_on"]
    pub filter_on: IntParam,
    /// LP+HP filter type, same three positions.
    #[id = "filter_lp_hp"]
    pub filter_lp_hp: IntParam,
}

impl Default for SynthToneParams {
    fn default() -> Self {
        let seconds = |name, default| {
            FloatParam::new(
                name,
                default,
                FloatRange::Skewed {
                    min: 0.0005,
                    max: 60.0,
                    factor: FloatRange::skew_factor(-3.0),
                },
            )
            .with_unit(" s")
        };
        const SWITCH: [&str; 3] = ["Follow", "Off", "On"];
        let switch = |name| {
            IntParam::new(name, 0, IntRange::Linear { min: 0, max: 2 })
                .with_value_to_string(std::sync::Arc::new(|i| {
                    SWITCH[i.clamp(0, 2) as usize].to_owned()
                }))
                .with_string_to_value(std::sync::Arc::new(|text| {
                    SWITCH
                        .iter()
                        .position(|s| s.eq_ignore_ascii_case(text.trim()))
                        .map(|i| i as i32)
                }))
        };
        Self {
            octave: IntParam::new("Synth Octave", 0, IntRange::Linear { min: -3, max: 3 }),
            osc_env_attack: seconds("Osc Env Attack", 0.005),
            osc_env_decay: seconds("Osc Env Decay", 0.3),
            detune: FloatParam::new("Detune", 0.3, FloatRange::Linear { min: 0.0, max: 1.0 }),
            seen_filter_model: AtomicI32::new(filter_model_index(FilterModel::Ladder24)),
            seen_filter_on: AtomicI32::new(0),
            filter_model: IntParam::new(
                "Filter Model",
                filter_model_index(FilterModel::Ladder24),
                IntRange::Linear {
                    min: 0,
                    max: FILTER_MODELS.len() as i32 - 1,
                },
            )
            .with_value_to_string(std::sync::Arc::new(|i| {
                filter_model_name(filter_model_from_index(i)).to_string()
            }))
            .with_string_to_value(std::sync::Arc::new(|text| {
                FILTER_MODELS
                    .iter()
                    .position(|m| filter_model_name(*m).eq_ignore_ascii_case(text.trim()))
                    .map(|i| i as i32)
            })),
            filter_env_attack: seconds("Filter Env Attack", 0.005),
            filter_env_decay: seconds("Filter Env Decay", 0.3),
            filter_env_release: seconds("Filter Env Release", 0.25),
            filter_env_velocity: BoolParam::new("Filter Env Velocity", false),
            osc_env_release: seconds("Osc Env Release", 0.25),
            osc_env_velocity: BoolParam::new("Osc Env Velocity", false),
            amp_velocity: IntParam::new("Amp Velocity", 3, IntRange::Linear { min: 0, max: 3 }),
            arp_direction: IntParam::new("Arp Direction", 0, IntRange::Linear { min: 0, max: 3 }),
            filter_on: switch("Filter On"),
            filter_lp_hp: switch("Filter LP+HP"),
        }
    }
}

/// All three synth layers.
#[derive(Params)]
pub struct SynthToneBank {
    #[nested(array, group = "Synth Tone")]
    pub layers: [SynthToneParams; SYNTH_LAYERS],
}

impl Default for SynthToneBank {
    fn default() -> Self {
        Self {
            layers: std::array::from_fn(|_| SynthToneParams::default()),
        }
    }
}

impl SynthToneBank {
    /// Writes what `g` lets the host drive (no allocation; audio-thread safe).
    pub(crate) fn sync_gated(&self, engine: &mut Stage4Engine, g: Gate) {
        let targets = [
            &mut engine.synth_a,
            &mut engine.synth_b,
            &mut engine.synth_c,
        ];
        for (p, t) in self.layers.iter().zip(targets) {
            g.with(&p.octave, |v| t.octave_offset = v.clamp(-3, 3) as i8);
            g.with(&p.osc_env_attack, |v| t.osc_env_attack_sec = v);
            g.with(&p.osc_env_decay, |v| t.osc_env_decay_sec = v);
            g.with(&p.detune, |v| t.supersaw_detune = v);
            let switch = |p: &IntParam| g.open(p).then(|| p.modulated_plain_value());
            let (lp_hp, on) = (switch(&p.filter_lp_hp), switch(&p.filter_on));
            let model_open = g.open(&p.filter_model);
            let v = p.filter_model.modulated_plain_value();
            let model = filter_model_from_index(v);
            let returned = on.is_some_and(|v| p.seen_filter_on.swap(v, Relaxed) != v);
            // A switch put back to Follow returns to the program's setting, unless the host picked
            // another type since. A rebuilt engine gets the same from the program load.
            if let Some((own_model, own_on, own_lp_hp)) = t.loaded_filter() {
                let picked = model_open && model != own_model;
                // With a picked type, turn the filter on only on the return, or on an engine
                // that LP+HP has not reached yet (a rebuilt one): a later bypass stays.
                if on == Some(0) {
                    if !picked {
                        t.filter_on = own_on;
                    } else if returned || (lp_hp == Some(2) && !t.filter_raw3) {
                        t.filter_on = true;
                    }
                }
                if lp_hp == Some(0) {
                    t.filter_raw3 = own_lp_hp && !picked;
                    if !picked {
                        t.filter_model = own_model;
                    }
                }
            }
            // Picking a type turns the filter on, as on the panel. An unchanged type leaves the
            // bypass alone: a sample preset switches the filter Off (manual p.29).
            if model_open {
                let moved = p.seen_filter_model.swap(v, Relaxed) != v;
                // LP+HP On holds the model at LP12: only a new pick takes it back.
                if moved || (lp_hp != Some(2) && t.filter_model != model) {
                    t.select_filter_model(model);
                    t.filter_on = true;
                }
            }
            // A moved time gives the layer its own filter envelope, as the panel edit does.
            for (param, slot) in [
                (&p.filter_env_attack, &mut t.filter_env_attack_sec),
                (&p.filter_env_decay, &mut t.filter_env_decay_sec),
                (&p.filter_env_release, &mut t.filter_env_release_sec),
            ] {
                g.with(param, |v| {
                    if *slot != v {
                        *slot = v;
                        t.filter_env_dedicated = true;
                    }
                });
            }
            g.with(&p.osc_env_release, |v| t.osc_env_release_sec = v);
            g.with(&p.osc_env_velocity, |v| t.osc_env_velocity = v);
            g.with(&p.amp_velocity, |v| {
                t.amp_velocity = v.clamp(0, 3) as f32 / 3.0;
            });
            g.with(&p.arp_direction, |v| t.arp_direction = v.clamp(0, 3) as u8);
            // LP+HP after the type above, which leaves it.
            g.with(&p.filter_lp_hp, |v| {
                if v > 0 {
                    t.filter_raw3 = v == 2;
                    if t.filter_raw3 {
                        t.filter_model = FilterModel::Lp12;
                    }
                }
            });
            g.with(&p.filter_on, |v| {
                if v > 0 {
                    t.filter_on = v == 2;
                }
            });
            g.with(&p.filter_env_velocity, |v| {
                t.filter_env_vel_amount = if v { 1.0 } else { 0.0 };
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(v: i32, min: i32, max: i32) -> IntParam {
        IntParam::new("t", v, IntRange::Linear { min, max })
    }

    fn float(v: f32) -> FloatParam {
        FloatParam::new(
            "t",
            v,
            FloatRange::Linear {
                min: 0.0,
                max: 60.0,
            },
        )
    }

    fn fields(e: &Stage4Engine) -> [(i8, f32, f32, f32, FilterModel, bool); 3] {
        [&e.synth_a, &e.synth_b, &e.synth_c].map(|s| {
            (
                s.octave_offset,
                s.osc_env_attack_sec,
                s.osc_env_decay_sec,
                s.supersaw_detune,
                s.filter_model,
                s.filter_on,
            )
        })
    }

    #[test]
    fn defaults_equal_the_engine_defaults() {
        let mut e = Stage4Engine::new(44_100.0);
        let before = fields(&e);
        SynthToneBank::default().sync_gated(&mut e, Gate::OPEN);
        assert_eq!(fields(&e), before);
    }

    #[test]
    fn values_reach_the_matching_layer_only() {
        let mut bank = SynthToneBank::default();
        bank.layers[1].octave = int(-2, -3, 3);
        bank.layers[1].osc_env_attack = float(0.5);
        bank.layers[1].osc_env_decay = float(2.0);
        bank.layers[1].detune = float(0.75);
        bank.layers[1].filter_model = int(4, 0, 4);
        let mut e = Stage4Engine::new(44_100.0);
        let before = fields(&e);
        e.synth_b.filter_on = false;
        bank.sync_gated(&mut e, Gate::OPEN);
        let after = fields(&e);
        assert_eq!(after[0], before[0]);
        assert_eq!(after[2], before[2]);
        assert_eq!(after[1], (-2, 0.5, 2.0, 0.75, FilterModel::HighPass, true));
    }

    #[test]
    fn the_filter_envelope_reaches_its_layer() {
        let mut bank = SynthToneBank::default();
        bank.layers[2].filter_env_attack = float(0.5);
        bank.layers[2].filter_env_decay = float(2.0);
        bank.layers[2].filter_env_release = float(1.0);
        bank.layers[2].filter_env_velocity = BoolParam::new("t", true);
        let mut e = Stage4Engine::new(44_100.0);
        e.synth_c.filter_env_dedicated = false;
        bank.sync_gated(&mut e, Gate::OPEN);
        let c = &e.synth_c;
        assert_eq!(
            (
                c.filter_env_attack_sec,
                c.filter_env_decay_sec,
                c.filter_env_release_sec
            ),
            (0.5, 2.0, 1.0)
        );
        assert!(c.filter_env_dedicated);
        assert_eq!(c.filter_env_vel_amount, 1.0);
        assert_eq!(e.synth_a.filter_env_vel_amount, 0.0);
    }

    #[test]
    fn the_release_and_velocity_settings_reach_their_layer() {
        let mut bank = SynthToneBank::default();
        bank.layers[1].osc_env_release = float(1.5);
        bank.layers[1].osc_env_velocity = BoolParam::new("t", true);
        bank.layers[1].amp_velocity = int(0, 0, 3);
        let mut e = Stage4Engine::new(44_100.0);
        bank.sync_gated(&mut e, Gate::OPEN);
        bank.layers[1].arp_direction = int(2, 0, 3);
        bank.sync_gated(&mut e, Gate::OPEN);
        assert_eq!(e.synth_b.arp_direction, 2);
        let b = &e.synth_b;
        assert_eq!((b.osc_env_release_sec, b.amp_velocity), (1.5, 0.0));
        assert!(b.osc_env_velocity);
        assert_eq!(e.synth_a.amp_velocity, 1.0);
    }

    #[test]
    fn the_filter_switches_write_only_off_follow() {
        let mut bank = SynthToneBank::default();
        bank.layers[0].filter_on = int(1, 0, 2);
        bank.layers[1].filter_lp_hp = int(2, 0, 2);
        let mut e = Stage4Engine::new(44_100.0);
        e.synth_c.filter_on = false;
        bank.sync_gated(&mut e, Gate::OPEN);
        assert!(!e.synth_a.filter_on);
        assert!(e.synth_b.filter_raw3);
        assert_eq!(e.synth_b.filter_model, FilterModel::Lp12);
        assert!(!e.synth_c.filter_on, "Follow leaves the bypass");
    }

    /// Synth A as a program load leaves it: filter off.
    fn bypassed_program(e: &mut Stage4Engine) {
        let dec = nord_core::cbin::SynthLayerDecoded {
            filter_on: false,
            filter_model: FilterModel::Lp24,
            ..Default::default()
        };
        let mut cutoff = nord_core::morph::MorphParameter::new(0.0);
        nord_core::synth_params::apply_decoded_layer(&mut e.synth_a, &mut cutoff, &dec);
    }

    #[test]
    fn lp_hp_on_does_not_reclaim_the_bypass_every_block() {
        let mut bank = SynthToneBank::default();
        bank.layers[0].filter_model = int(4, 0, 4);
        bank.layers[0].filter_lp_hp = int(2, 0, 2);
        let mut e = Stage4Engine::new(44_100.0);
        bank.sync_gated(&mut e, Gate::OPEN);
        e.synth_a.filter_on = false;
        bank.sync_gated(&mut e, Gate::OPEN);
        assert!(!e.synth_a.filter_on);
        assert!(e.synth_a.filter_raw3);
    }

    #[test]
    fn follow_returns_the_switches_to_the_program() {
        let mut bank = SynthToneBank::default();
        bank.layers[0].filter_model = int(1, 0, 4);
        bank.layers[0].seen_filter_model = AtomicI32::new(1);
        bank.layers[0].filter_on = int(2, 0, 2);
        bank.layers[0].filter_lp_hp = int(2, 0, 2);
        let mut e = Stage4Engine::new(44_100.0);
        bypassed_program(&mut e);
        bank.sync_gated(&mut e, Gate::OPEN);
        assert!(e.synth_a.filter_on && e.synth_a.filter_raw3);
        bank.layers[0].filter_on = int(0, 0, 2);
        bank.layers[0].filter_lp_hp = int(0, 0, 2);
        bank.sync_gated(&mut e, Gate::OPEN);
        let a = &e.synth_a;
        assert_eq!(
            (a.filter_on, a.filter_raw3, a.filter_model),
            (false, false, FilterModel::Lp24)
        );
    }

    #[test]
    fn an_unchanged_filter_type_keeps_the_bypass() {
        let mut e = Stage4Engine::new(44_100.0);
        e.synth_a.filter_on = false;
        SynthToneBank::default().sync_gated(&mut e, Gate::OPEN);
        assert!(!e.synth_a.filter_on);
    }

    #[test]
    fn a_host_pick_of_lp12_leaves_lp_hp() {
        let mut bank = SynthToneBank::default();
        let mut e = Stage4Engine::new(44_100.0);
        // A program of the LP+HP type, as `synth_params` loads it.
        e.synth_a.filter_model = FilterModel::Lp12;
        e.synth_a.filter_raw3 = true;
        bank.layers[0].filter_model = int(0, 0, 4);
        bank.sync_gated(&mut e, Gate::OPEN);
        assert!(!e.synth_a.filter_raw3);
        // An unmoved parameter leaves a later LP+HP (a program or NRPN load) alone.
        e.synth_a.filter_raw3 = true;
        bank.sync_gated(&mut e, Gate::OPEN);
        assert!(e.synth_a.filter_raw3);
    }

    #[test]
    fn filter_model_indices_round_trip() {
        for (i, m) in FILTER_MODELS.into_iter().enumerate() {
            assert_eq!(filter_model_index(m), i as i32);
            assert_eq!(filter_model_from_index(i as i32), m);
        }
        assert_eq!(filter_model_from_index(99), FilterModel::HighPass);
    }

    #[test]
    fn ids_follow_the_additive_scheme() {
        let ids: Vec<String> = SynthToneBank::default()
            .param_map()
            .into_iter()
            .map(|(id, _, _)| id)
            .collect();
        assert_eq!(ids.len(), 15 * SYNTH_LAYERS);
        assert!(ids.contains(&"filter_lp_hp_3".to_string()));
        assert!(ids.contains(&"arp_direction_1".to_string()));
        assert!(ids.contains(&"amp_velocity_1".to_string()));
        assert!(ids.contains(&"filter_env_release_2".to_string()));
        assert!(ids.contains(&"octave_1".to_string()));
        assert!(ids.contains(&"filter_model_3".to_string()));
    }

    /// Synth Filter On and LP+HP driven by the host over a held program, the type held or armed.
    fn held(armed: &[&str]) -> Box<crate::params::Stage4Params> {
        let p = Box::new(crate::params::Stage4Params::default());
        p.program_hold.bind(&p);
        p.program_hold.hold(u32::MAX);
        for id in armed {
            p.program_hold.arm_param(id);
        }
        p
    }

    fn loaded(on: bool) -> Stage4Engine {
        let mut e = Stage4Engine::new(44_100.0);
        let dec = nord_core::cbin::SynthLayerDecoded {
            filter_on: on,
            filter_model: FilterModel::Lp24,
            ..Default::default()
        };
        let mut cutoff = nord_core::morph::MorphParameter::new(0.0);
        nord_core::synth_params::apply_decoded_layer(&mut e.synth_a, &mut cutoff, &dec);
        e
    }

    fn switches(e: &Stage4Engine) -> (bool, bool, FilterModel) {
        let a = &e.synth_a;
        (a.filter_on, a.filter_raw3, a.filter_model)
    }

    fn sync(p: &crate::params::Stage4Params, e: &mut Stage4Engine) {
        p.synth_tone.sync_gated(e, Gate::new(&p.program_hold));
    }

    #[test]
    fn a_reset_after_follow_matches_the_live_engine_with_the_type_held() {
        for (id, other) in [("syntht_filter_on_1", 1), ("syntht_filter_lp_hp_1", 2)] {
            let mut p = held(&[id]);
            let set = |p: &mut crate::params::Stage4Params, v| {
                if id == "syntht_filter_on_1" {
                    p.synth_tone.layers[0].filter_on = int(v, 0, 2);
                } else {
                    p.synth_tone.layers[0].filter_lp_hp = int(v, 0, 2);
                }
            };
            let mut live = loaded(true);
            set(&mut p, other);
            sync(&p, &mut live);
            assert_ne!(switches(&live), switches(&loaded(true)), "{id}");
            set(&mut p, 0);
            sync(&p, &mut live);
            let mut fresh = loaded(true);
            sync(&p, &mut fresh);
            assert_eq!(switches(&live), switches(&fresh), "{id}");
            assert_eq!(switches(&live), (true, false, FilterModel::Lp24), "{id}");
        }
    }

    #[test]
    fn a_bypass_survives_a_picked_type_with_follow_and_lp_hp() {
        let mut p = held(&[
            "syntht_filter_on_1",
            "syntht_filter_lp_hp_1",
            "syntht_filter_model_1",
        ]);
        p.synth_tone.layers[0].filter_model = int(4, 0, 4);
        p.synth_tone.layers[0].filter_lp_hp = int(2, 0, 2);
        let mut e = loaded(false);
        sync(&p, &mut e);
        assert!(e.synth_a.filter_on, "the pick turns it on");
        let mut fresh = loaded(false);
        sync(&p, &mut fresh);
        assert_eq!(switches(&fresh), switches(&e));
        e.synth_a.filter_on = false;
        sync(&p, &mut e);
        assert_eq!(switches(&e), (false, true, FilterModel::Lp12));
    }

    #[test]
    fn lp_hp_off_again_leaves_the_lp12_the_editor_wrote() {
        let mut p = held(&["syntht_filter_lp_hp_1", "syntht_filter_model_1"]);
        let lp24 = filter_model_index(FilterModel::Lp24);
        let lp12 = filter_model_index(FilterModel::Lp12);
        let mut e = loaded(true);
        for (model, lp_hp) in [(lp24, 0), (lp12, 2), (lp12, 1)] {
            p.synth_tone.layers[0].filter_model = int(model, 0, 4);
            p.synth_tone.layers[0].filter_lp_hp = int(lp_hp, 0, 2);
            sync(&p, &mut e);
        }
        assert_eq!(switches(&e), (true, false, FilterModel::Lp12));
    }
}
