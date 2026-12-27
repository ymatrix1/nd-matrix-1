//! Level of the firmware WAVE stage in the engine's oscillator convention (D140): an oscillator
//! stage plays at `0.4 x` its DSP level (`GAIN_PER_P16` times the `0.25` voice constant of
//! `render.rs`). Without a table row the voice constant alone applies.

use super::*;

/// RMS of a held note 60 on the WAVE stage, filter off, in the strip chain with `table`.
fn steady_rms(table: Option<PTableSpec>) -> f32 {
    prepare_wave_bank();
    let mut s = SynthLayer::new(48_000.0);
    // the Drive stage (default on) would compress the level measured here
    s.fw_filter_drive = false;
    s.chain = SynthChain::FirmwareStrip;
    s.filter_on = false;
    s.osc_mode = SynthOscMode::Wavetable;
    s.p_wave = PWave::Sampled;
    s.p_table = table.map(|t| t.table());
    s.wave_bank = true;
    s.note_on(60, 127);
    let mut acc = 0.0f64;
    for i in 0..48_000 {
        let [l, _] = s.render_frame();
        if i >= 24_000 {
            acc += f64::from(l * l);
        }
    }
    (acc / 24_000.0).sqrt() as f32
}

#[test]
fn the_wave_stage_plays_at_the_stage_level_convention() {
    let built_in = steady_rms(Some(PTableSpec::BUILTIN));
    let bare = steady_rms(None);
    let db = 20.0 * (built_in / bare).log10();
    assert!(
        (db - 20.0 * 1.6_f32.log10()).abs() < 0.05,
        "stage gain {db:+.2} dB over the voice constant, want +4.08"
    );
}

#[test]
fn the_wave_stage_level_does_not_follow_the_sampled_row() {
    // the `Sampled` row levels samples and the placeholder bank; the stage carries its own `P[16]`
    let built_in = steady_rms(Some(PTableSpec::BUILTIN));
    // gain 0.1 instead of the built-in 1.0
    let quiet = PTableSpec::parse("sampled=0.1/0/1/0.5/1").expect("a Sampled row");
    let moved = steady_rms(Some(quiet));
    assert!((built_in - moved).abs() < 1e-6, "{built_in} vs {moved}");
}
