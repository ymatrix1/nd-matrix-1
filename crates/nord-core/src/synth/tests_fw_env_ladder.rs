//! `fw_env_law_ladder`: the firmware filter envelope law on Ladder24 layers only. The case is
//! A:18 Shoreline Whl layer A, a kick made by a noise layer whose Ladder24 filter rings at
//! resonance 1.0 while the envelope sweeps the cutoff down from knob 0.

use super::fw_knob_laws::{EnvKnobs, StripKnobs};
use super::p_table::PWave;
use super::*;

/// The values of the Shoreline kick layer (stored knobs, not file bytes).
fn kick(model: FilterModel, scoped: bool) -> SynthLayer {
    let mut s = SynthLayer::new(48_000.0);
    s.chain = SynthChain::FirmwareStrip;
    s.p_table = Some(PTableSpec::BUILTIN.table());
    s.p_wave = PWave::Noise;
    s.strip_stage = Some(FwStage::Noise);
    s.strip_stages = true;
    s.filter_model = model;
    s.cutoff_hz = 13.75;
    s.resonance = 1.0;
    s.fw_resonance = true;
    s.filter_env_amount = 0.59;
    s.filter_env_dedicated = true;
    s.strip_knobs = Some(StripKnobs {
        amp: EnvKnobs {
            attack: 0,
            decay: 84,
            release: 54,
        },
        filter: EnvKnobs {
            attack: 1,
            decay: 33,
            release: 45,
        },
    });
    s.fw_ladder_law = true;
    s.fw_ladder_rate = true;
    s.fw_osc_pre_filter = true;
    s.fw_env_law_ladder = scoped;
    // the fitted cutoff path (default until D2160) is what this test reads
    s.fw_cutoff = false;
    s
}

fn render(s: &mut SynthLayer) -> Vec<f32> {
    s.note_on(48, 90);
    (0..9_600).map(|_| s.render_frame()[0]).collect()
}

fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0f32, |m, v| m.max(v.abs()))
}

fn same(a: &[f32], b: &[f32]) -> bool {
    a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
}

#[test]
fn the_switch_is_off_by_default() {
    assert!(!SynthLayer::new(48_000.0).fw_env_law_ladder);
}

#[test]
fn the_kick_rings_at_least_12_db_louder_with_the_firmware_sweep() {
    let off = peak(&render(&mut kick(FilterModel::Ladder24, false)));
    let on = peak(&render(&mut kick(FilterModel::Ladder24, true)));
    assert!(on.is_finite() && on < 8.0, "peak {on}");
    assert!(on > 4.0 * off, "off {off} on {on}");
}

#[test]
fn on_a_ladder_layer_it_equals_the_full_envelope_law() {
    let mut full = kick(FilterModel::Ladder24, false);
    full.fw_env_law = true;
    let scoped = render(&mut kick(FilterModel::Ladder24, true));
    assert!(same(&render(&mut full), &scoped));
}

#[test]
fn other_filter_models_are_bit_identical() {
    for m in [FilterModel::Lp12, FilterModel::Lp24, FilterModel::BandPass] {
        let off = render(&mut kick(m, false));
        let on = render(&mut kick(m, true));
        assert!(same(&off, &on), "{m:?}");
    }
}
