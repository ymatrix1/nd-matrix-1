//! Synth panel switches and knobs change what the player hears
//! (`docs/research/test-coverage-2026-12-29.md`, weak area 4).
//!
//! MIDI CC59 (filter cutoff) is not here: it does nothing without a cutoff morph
//! (bean `ns4-cc59`).

#[path = "support/player.rs"]
mod player;

use nord_core::engine::Stage4Engine;
use nord_core::midi::cc;
use nord_core::morph::LayerId;
use nord_core::synth::{FilterModel, LfoDestination, VaWaveform, VibratoMode};
use player::*;

/// A sawtooth with a half closed filter, so that the knobs have something to work on.
fn synth() -> Stage4Engine {
    let mut e = rig(LayerId::SynthA);
    e.synth_a.waveform = VaWaveform::Saw;
    e.synth_a.cutoff_hz = 1_200.0;
    e
}

#[test]
fn every_synth_control_is_heard() {
    assert_each_is_heard(
        synth,
        one_note,
        &[
            ("Cutoff down", |e| e.synth_a.cutoff_hz = 300.0),
            ("Cutoff up", |e| e.synth_a.cutoff_hz = 8_000.0),
            ("Resonance", |e| control(e, cc::SYNTH_FILTER_RESONANCE, 110)),
            ("Unison", |e| e.synth_a.unison = 2),
            ("Vibrato", |e| {
                e.synth_a.vibrato_mode = VibratoMode::On;
                e.synth_a.vibrato_depth_cents = 50.0;
            }),
            ("LFO to cutoff", |e| {
                e.synth_a.lfo_dest = LfoDestination::FilterCutoff;
                e.synth_a.lfo_amount = 1.0;
            }),
            ("Amp attack", |e| e.synth_a.attack_sec = 0.8),
            ("Octave", |e| e.synth_a.octave_offset = 1),
            ("Layer fader", |e| control(e, cc::SYNTH_LAYER_A_LEVEL, 60)),
        ],
    );
}

#[test]
fn the_waveforms_differ() {
    assert_all_differ(
        synth,
        one_note,
        &[
            ("Waveform Pulse", |e| e.synth_a.waveform = VaWaveform::Pulse),
            ("Waveform Sine", |e| e.synth_a.waveform = VaWaveform::Sine),
        ],
    );
}

#[test]
fn the_filter_types_differ() {
    assert_all_differ(
        synth,
        one_note,
        &[
            ("Filter off", |e| e.synth_a.filter_on = false),
            ("Filter HP", |e| {
                e.synth_a.filter_model = FilterModel::HighPass
            }),
            ("Filter BP", |e| {
                e.synth_a.filter_model = FilterModel::BandPass
            }),
        ],
    );
}

#[test]
fn a_longer_amp_release_is_heard_after_the_key_is_let_go() {
    let tail = |release_sec: f32| {
        let mut e = synth();
        e.synth_a.release_sec = release_sec;
        press(&mut e, 60, 90);
        let held = rms(&render(&mut e, 0.5));
        release(&mut e, 60);
        level_after_db(&mut e, 0.6, held)
    };
    let (short, long) = (tail(0.01), tail(4.0));
    assert!(long > -30.0 && long - short > 20.0, "{short} dB, {long} dB");
}
