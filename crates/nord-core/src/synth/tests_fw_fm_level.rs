//! Level of the opt-in firmware FM voice (`--synth-fw-fm`, D305) in the engine's oscillator
//! convention (D140, `docs/research/synth-osc-gain-oracle.md`): an oscillator stage plays at
//! `0.4 x` its DSP level (`GAIN_PER_P16` times the `0.25` voice constant of `render.rs`).

use super::fw_fm::FmProgram;
use super::*;

/// RMS of a held note 60, filter off, in the strip chain with `table`, after `setup`.
fn steady_rms(table: PTableSpec, setup: impl Fn(&mut SynthLayer)) -> f32 {
    let mut s = SynthLayer::new(48_000.0);
    // the Drive stage (default on) would compress the level measured here
    s.fw_filter_drive = false;
    s.chain = SynthChain::FirmwareStrip;
    s.filter_on = false;
    s.p_table = Some(table.table());
    setup(&mut s);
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

fn firmware_fm(s: &mut SynthLayer) {
    s.osc_mode = SynthOscMode::Fm;
    s.p_wave = PWave::Fm;
    s.fw_fm_voice = true;
    // FM-H, category 1 (type 49), ratio 2: at depth 0 only the carrier sine remains, which the
    // LLE voice record holds at -15.05 dB RMS = a 0.25 peak sine (`Synth Clarinet`).
    s.fw_fm_program = FmProgram::select(1, 0, 2);
    s.fm_amount = 0.0;
}

fn sine_at_oracle_level(s: &mut SynthLayer) {
    s.waveform = VaWaveform::Sine;
    s.p_wave = PWave::Other;
}

#[test]
fn firmware_fm_plays_at_the_stage_level_convention() {
    let fm = steady_rms(PTableSpec::BUILTIN, firmware_fm);
    let sine = steady_rms(PTableSpec::oracle(), sine_at_oracle_level);
    let db = 20.0 * (fm / sine).log10();
    assert!(
        db.abs() < 0.1,
        "firmware FM is {db:+.2} dB off the sine stage"
    );
}

#[test]
fn firmware_fm_level_does_not_follow_the_placeholder_row() {
    // `--synth-p oracle` lowers the `Fm` row for the full-scale placeholder; the stage already
    // carries its own `P[16]`, so the row must not scale it a second time.
    let built_in = steady_rms(PTableSpec::BUILTIN, firmware_fm);
    let oracle = steady_rms(PTableSpec::oracle(), firmware_fm);
    assert!((built_in - oracle).abs() < 1e-6, "{built_in} vs {oracle}");
}
