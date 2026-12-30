//! Manual p.49-52 behaviours of one layer chain (`docs/manual-features.tsv`, rows M49 to M52).

use super::super::support::{filter_chain, tone_gain_db};
use super::super::*;
use crate::morph::{MorphControllers, MorphParameter};

const FS: f32 = 48_000.0;

fn dry_chain() -> LayerFxChain {
    let mut fx = LayerFxChain::new(FS);
    fx.reverb_model = ReverbModel::Off;
    fx
}

/// `n` frames of a 220 Hz burst of 20 ms followed by silence.
fn burst(fx: &mut LayerFxChain, n: usize) -> Vec<[f32; 2]> {
    (0..n)
        .map(|i| {
            let x = if i < 960 {
                0.4 * (std::f32::consts::TAU * 220.0 * i as f32 / FS).sin()
            } else {
                0.0
            };
            fx.process_frame([x, x])
        })
        .collect()
}

fn energy(s: &[[f32; 2]]) -> f32 {
    s.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum()
}

#[test]
fn the_default_wah_sweeps_at_its_rate_and_amount_is_the_dry_wet_balance() {
    let out = |amount: f32| {
        let mut fx = dry_chain();
        fx.mod1_type = Mod1Type::Wah;
        fx.mod1_rate_hz = 2.0;
        fx.mod1_amount = amount;
        (0..48_000)
            .map(|i| {
                let x = 0.2 * (std::f32::consts::TAU * 900.0 * i as f32 / FS).sin();
                fx.process_frame([x, x])[0]
            })
            .collect::<Vec<_>>()
    };
    let rms = |s: &[f32]| (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt();
    let (dry, wet) = (out(0.0), out(1.0));
    // no sweep at amount 0: every 50 ms has the level of the input
    for w in dry[4800..].chunks(2400) {
        assert!((rms(w) - 0.2 / 2f32.sqrt()).abs() < 0.01, "{}", rms(w));
    }
    let levels: Vec<f32> = wet[4800..].chunks(2400).map(rms).collect();
    let max = levels.iter().copied().fold(0.0, f32::max);
    let min = levels.iter().copied().fold(f32::MAX, f32::min);
    assert!(max > 2.0 * min, "the filter sweeps: {min}..{max}");
}

#[test]
fn delay_dry_wet_balances_the_input_and_the_repeats() {
    let run = |mix: f32| {
        let mut fx = dry_chain();
        fx.delay_enabled = true;
        fx.delay_time_ms = 100.0;
        fx.delay_mix = mix;
        fx.snap_delay_time(120.0);
        burst(&mut fx, 9600)
    };
    let (dry, half, wet) = (run(0.0), run(0.5), run(1.0));
    let repeat = 4800..6000;
    assert!(energy(&dry[repeat.clone()]) < 1e-6, "no repeats at Dry");
    assert!(energy(&half[repeat.clone()]) > 1e-3);
    assert!(energy(&wet[repeat.clone()]) > energy(&half[repeat]));
    assert!(
        energy(&wet[..960]) < energy(&dry[..960]),
        "Wet drops the dry"
    );
}

#[test]
fn a_short_ping_pong_gives_different_reflections_left_and_right() {
    let mut fx = dry_chain();
    fx.delay_enabled = true;
    fx.delay_ping_pong = true;
    fx.delay_time_ms = 20.0;
    fx.delay_mix = 0.8;
    fx.delay_feedback = 0.6;
    fx.snap_delay_time(120.0);
    let out = burst(&mut fx, 9600);
    let diff: f32 = out[960..].iter().map(|f| (f[0] - f[1]).abs()).sum();
    let level: f32 = out[960..].iter().map(|f| f[0].abs() + f[1].abs()).sum();
    assert!(diff > 0.2 * level, "{diff} of {level}");
}

/// The firmware Analog chain (`delay_analog_fw`, opt-in) filters the repeats; the default engine
/// model only adds drive.
#[test]
fn the_firmware_analog_delay_filters_its_repeats_differently() {
    // energy of the second repeat of a quiet burst, so the analog saturation plays no part
    let repeat = |analog: bool, hz: f32| {
        let mut fx = dry_chain();
        fx.delay_enabled = true;
        fx.delay_analog = analog;
        fx.firmware_fx.delay_analog_fw = true;
        fx.delay_time_ms = 50.0;
        fx.delay_mix = 0.8;
        fx.delay_feedback = 0.7;
        fx.snap_delay_time(120.0);
        let out: Vec<[f32; 2]> = (0..9600)
            .map(|i| {
                let x = if i < 960 {
                    0.02 * (std::f32::consts::TAU * hz * i as f32 / FS).sin()
                } else {
                    0.0
                };
                fx.process_frame([x, x])
            })
            .collect();
        energy(&out[4800..7200])
    };
    let tilt = |analog| repeat(analog, 6000.0) / repeat(analog, 300.0);
    assert!(
        tilt(true) < 0.7 * tilt(false),
        "{} vs {}",
        tilt(true),
        tilt(false)
    );
}

#[test]
fn with_no_amp_model_drive_is_an_overdrive_on_the_neutral_eq() {
    let gain = |drive: f32, level: f32| {
        let mut fx = dry_chain();
        fx.drive_amount = drive;
        let mut peak = 0.0f32;
        for i in 0..4800 {
            let x = level * (std::f32::consts::TAU * 440.0 * i as f32 / FS).sin();
            peak = peak.max(fx.process_frame([x, x])[0].abs());
        }
        peak / level
    };
    // no drive: the same gain at both levels
    assert!((gain(0.0, 0.05) - gain(0.0, 0.8)).abs() < 0.02);
    // driven: a loud input is compressed against a quiet one
    assert!(gain(1.0, 0.8) < 0.7 * gain(1.0, 0.05));
}

/// The default (firmware) shelves have most of their gain at the manual's frequency.
#[test]
fn eq_bass_and_treble_are_shelves_at_100_hz_and_4_khz_of_15_db() {
    let gain = |bass: f32, treble: f32, hz: f32| {
        let mut fx = dry_chain();
        fx.eq_bass_db = bass;
        fx.eq_treble_db = treble;
        tone_gain_db(&mut fx, hz) - tone_gain_db(&mut dry_chain(), hz)
    };
    for db in [15.0, -15.0f32] {
        // full gain at the far end of the shelf, measured in the direction of `db`
        let part = |bass: f32, treble: f32, hz: f32| gain(bass, treble, hz) / db;
        assert!((part(db, 0.0, 20.0) - 1.0).abs() < 0.06);
        assert!((part(0.0, db, 18_000.0) - 1.0).abs() < 0.06);
        assert!((0.6..0.9).contains(&part(db, 0.0, 100.0)));
        assert!((0.6..0.9).contains(&part(0.0, db, 4000.0)));
        assert!(part(db, 0.0, 4000.0) < 0.1);
        assert!(part(0.0, db, 100.0) < 0.1);
    }
}

#[test]
fn bass_treble_and_drive_still_work_with_the_lp24_filter() {
    let gain = |set: fn(&mut LayerFxChain), hz: f32| {
        let mut fx = filter_chain(AmpCabinet::LpFilter, 2000.0, 0.0);
        set(&mut fx);
        tone_gain_db(&mut fx, hz)
    };
    let flat = |_: &mut LayerFxChain| {};
    assert!(gain(|fx| fx.eq_bass_db = 12.0, 60.0) > gain(flat, 60.0) + 6.0);
    assert!(gain(|fx| fx.eq_treble_db = 12.0, 6000.0) > gain(flat, 6000.0) + 6.0);
    assert!((gain(|fx| fx.drive_amount = 1.0, 200.0) - gain(flat, 200.0)).abs() > 1.0);
}

#[test]
fn the_compressor_lifts_quiet_sound_relative_to_loud_sound() {
    let gain = |on: bool, level: f32| {
        let mut fx = dry_chain();
        fx.comp_enabled = on;
        fx.comp_amount = 1.0;
        let mut peak = 0.0f32;
        for i in 0..48_000 {
            let x = level * (std::f32::consts::TAU * 440.0 * i as f32 / FS).sin();
            let y = fx.process_frame([x, x])[0];
            if i >= 24_000 {
                peak = peak.max(y.abs());
            }
        }
        peak / level
    };
    assert!((gain(false, 0.05) - gain(false, 0.8)).abs() < 0.02);
    assert!(gain(true, 0.05) > 1.2 * gain(true, 0.8));
}

#[test]
fn reverb_dry_wet_follows_its_morph() {
    let mut fx = LayerFxChain::new(FS);
    fx.morph.reverb_amount = MorphParameter {
        base: 0.2,
        delta_wheel: 0.6,
        delta_aftertouch: 0.0,
        delta_pedal: 0.0,
    };
    fx.apply_morph(&MorphControllers {
        mod_wheel: 1.0,
        ..Default::default()
    });
    assert!((fx.reverb_mix - 0.8).abs() < 1e-6, "{}", fx.reverb_mix);
}
