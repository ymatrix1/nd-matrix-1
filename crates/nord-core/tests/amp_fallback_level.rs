//! Without the OS update file (the CI case) the Amp plays at the level it has with it (D1371).
//!
//! The targets are dBFS RMS of this chain **with** the v1.66 file (`NS4_WAVE_TABLES`), so a run
//! with the file checks the recorded numbers and a run without it checks the stand-in of
//! `fx/drive_fallback.rs` against them.

use nord_core::fx::{amp_drive_firmware_loaded, AmpCabinet, LayerFxChain, ReverbModel};
use std::f32::consts::TAU;

const FS: f32 = 48_000.0;
const DRIVES: [f32; 4] = [0.0, 0.3, 0.7, 1.0];
/// `(amp, variation, two tone dBFS per drive, chord dBFS per drive)`.
type Row = (AmpCabinet, bool, [f64; 4], [f64; 4]);

const TARGETS: [Row; 7] = [
    (
        AmpCabinet::Twin,
        false,
        [-18.50, -17.30, -23.87, -25.71],
        [-12.20, -14.22, -23.25, -25.05],
    ),
    (
        AmpCabinet::Twin,
        true,
        [-15.81, -13.58, -19.33, -21.02],
        [-10.66, -12.22, -20.82, -22.49],
    ),
    (
        AmpCabinet::Jc,
        false,
        [-17.31, -19.73, -30.01, -31.93],
        [-17.53, -20.45, -29.69, -31.57],
    ),
    (
        AmpCabinet::Jc,
        true,
        [-13.66, -15.63, -26.78, -31.47],
        [-14.33, -18.29, -30.42, -34.80],
    ),
    (
        AmpCabinet::Small,
        false,
        [-16.97, -15.69, -22.93, -24.67],
        [-16.00, -17.28, -25.15, -26.88],
    ),
    (
        AmpCabinet::Small,
        true,
        [-12.93, -12.59, -21.96, -23.89],
        [-13.37, -16.66, -24.50, -26.13],
    ),
    (
        AmpCabinet::Off,
        false,
        [-16.48, -14.24, -17.81, -18.96],
        [-12.49, -11.62, -17.30, -18.72],
    ),
];

/// Drives of the low and mid register case.
const LOW_DRIVES: [f32; 4] = [0.0, 0.2, 0.7, 1.0];
/// Its signals: single tones at 0.2 (-17 dBFS RMS) and a bass register chord.
type Signal = (&'static str, fn(f32) -> f32);
const LOW_SIGNALS: [Signal; 7] = [
    ("55 Hz", |t| 0.2 * (TAU * 55.0 * t).sin()),
    ("82 Hz", |t| 0.2 * (TAU * 82.4 * t).sin()),
    ("110 Hz", |t| 0.2 * (TAU * 110.0 * t).sin()),
    ("196 Hz", |t| 0.2 * (TAU * 196.0 * t).sin()),
    ("392 Hz", |t| 0.2 * (TAU * 392.0 * t).sin()),
    ("880 Hz", |t| 0.2 * (TAU * 880.0 * t).sin()),
    ("bass chord", bass_chord),
];
/// `(amp, variation, dBFS per signal and drive)`, recorded with the file.
type LowRow = (AmpCabinet, bool, [[f64; 4]; 7]);

const LOW_TARGETS: [LowRow; 6] = [
    (
        AmpCabinet::Twin,
        false,
        [
            [-18.02, -17.20, -24.06, -25.87],
            [-16.09, -15.01, -22.65, -24.46],
            [-15.29, -14.14, -22.03, -23.83],
            [-16.08, -14.85, -22.75, -24.49],
            [-19.44, -18.20, -25.11, -26.83],
            [-32.32, -27.63, -26.13, -27.92],
            [-14.17, -14.55, -22.98, -24.72],
        ],
    ),
    (
        AmpCabinet::Twin,
        true,
        [
            [-18.39, -17.51, -23.89, -25.53],
            [-15.80, -14.67, -22.13, -23.73],
            [-14.40, -13.22, -21.00, -22.62],
            [-14.04, -12.81, -20.49, -22.13],
            [-17.79, -16.51, -22.05, -23.73],
            [-24.44, -20.91, -21.03, -22.83],
            [-13.06, -13.44, -21.45, -23.03],
        ],
    ),
    (
        AmpCabinet::Jc,
        false,
        [
            [-8.51, -7.65, -14.59, -16.51],
            [-21.59, -20.37, -27.33, -29.17],
            [-23.44, -22.08, -29.09, -30.90],
            [-24.15, -22.70, -29.48, -31.25],
            [-23.93, -22.59, -30.04, -31.86],
            [-21.72, -21.24, -31.10, -33.04],
            [-19.54, -19.82, -27.67, -29.48],
        ],
    ),
    (
        AmpCabinet::Jc,
        true,
        [
            [-19.27, -21.23, -32.88, -37.37],
            [-17.11, -18.71, -31.04, -35.52],
            [-16.77, -18.09, -29.77, -34.24],
            [-19.70, -20.52, -29.51, -33.73],
            [-22.60, -23.93, -32.89, -36.96],
            [-17.34, -18.75, -30.93, -35.72],
            [-16.08, -18.14, -30.72, -35.09],
        ],
    ),
    (
        AmpCabinet::Small,
        false,
        [
            [-33.22, -32.29, -34.98, -35.24],
            [-30.39, -29.12, -32.47, -33.22],
            [-28.37, -27.02, -30.85, -31.90],
            [-24.90, -23.39, -27.84, -29.40],
            [-20.85, -19.22, -25.75, -27.47],
            [-15.60, -14.20, -21.93, -23.82],
            [-22.37, -22.35, -28.46, -29.82],
        ],
    ),
    (
        AmpCabinet::Small,
        true,
        [
            [-63.09, -61.25, -51.28, -44.41],
            [-53.25, -51.00, -42.04, -38.01],
            [-46.22, -43.84, -36.48, -34.20],
            [-32.97, -30.61, -28.91, -29.73],
            [-19.52, -18.15, -25.94, -27.76],
            [-11.22, -11.16, -22.11, -24.04],
            [-21.76, -21.04, -25.33, -26.16],
        ],
    ),
];

/// A C major chord from C2 (C2 E2 G2 C3), 8 harmonics per note.
fn bass_chord(t: f32) -> f32 {
    [65.41f32, 82.41, 98.0, 130.81]
        .iter()
        .flat_map(|f| (1..=8).map(move |h| (TAU * f * h as f32 * t).sin() / h as f32))
        .sum::<f32>()
        * 0.09
}

/// Two tones, 220 Hz and 1.5 kHz, at 0.15 each (-16.5 dBFS RMS).
fn two_tone(t: f32) -> f32 {
    0.15 * ((TAU * 220.0 * t).sin() + (TAU * 1500.0 * t).sin())
}

/// A C major chord of 12 harmonics per note, peak under full scale.
fn chord(t: f32) -> f32 {
    [130.81f32, 164.81, 196.0, 261.63]
        .iter()
        .flat_map(|f| (1..=12).map(move |h| (TAU * f * h as f32 * t).sin() / h as f32))
        .sum::<f32>()
        * 0.12
}

/// `(rms, peak)` in dBFS of half a second of `src` through one layer chain.
fn level(cab: AmpCabinet, variation: bool, drive: f32, src: fn(f32) -> f32) -> (f64, f64) {
    let mut fx = LayerFxChain::new(FS);
    fx.reverb_model = ReverbModel::Off;
    fx.delay_enabled = false;
    fx.comp_enabled = false;
    fx.amp_cabinet = cab;
    fx.amp_variation = variation;
    fx.drive_amount = drive;
    let (mut sum, mut n, mut peak) = (0.0f64, 0.0f64, 0.0f32);
    for k in 0..24_000 {
        let x = src(k as f32 / FS);
        let y = fx.process_frame([x, x])[0];
        // `max` drops a NaN and every comparison with one is false
        assert!(
            y.is_finite(),
            "{cab:?} {variation} drive {drive}: {y} at frame {k}"
        );
        peak = peak.max(y.abs());
        if k >= 6_000 {
            sum += f64::from(y).powi(2);
            n += 1.0;
        }
    }
    (10.0 * (sum / n).log10(), 20.0 * f64::from(peak).log10())
}

fn check() {
    let with_file = loaded_after_a_chain();
    // measured: 0.0 dB with the file (rounded targets), 2.4 dB worst without it
    let tolerance = if with_file { 0.1 } else { 4.0 };
    let mut failed = Vec::new();
    for (cab, variation, two, chords) in TARGETS {
        for (src, want) in [(two_tone as fn(f32) -> f32, two), (chord, chords)] {
            for (drive, want) in DRIVES.into_iter().zip(want) {
                let (rms, peak) = level(cab, variation, drive, src);
                if std::env::var_os("NS4_LEVEL_PRINT").is_some() {
                    println!("LEVEL {cab:?} {variation} {drive} {rms:.2} {peak:.2}");
                }
                // the firmware stage itself passes full scale at drive 0 (Twin, +0.2 dBFS)
                if (rms - want).abs() > tolerance || (!with_file && peak >= 0.0) {
                    failed.push(format!(
                        "{cab:?} {variation} {drive}: {rms:.2} dB, want {want}, peak {peak:.2}"
                    ));
                }
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

fn check_low() {
    let with_file = loaded_after_a_chain();
    // measured: 0.0 dB with the file (rounded targets), 3.6 dB worst without it
    let tolerance = if with_file { 0.1 } else { 6.0 };
    let print = std::env::var_os("NS4_LEVEL_PRINT").is_some();
    let mut failed = Vec::new();
    let mut worst = 0.0f64;
    for (cab, variation, rows) in LOW_TARGETS {
        for ((name, src), want) in LOW_SIGNALS.into_iter().zip(rows) {
            for (drive, want) in LOW_DRIVES.into_iter().zip(want) {
                let (rms, peak) = level(cab, variation, drive, src);
                if print {
                    println!("LOW {cab:?} {variation} {name} {drive} {rms:.2} {peak:.2}");
                }
                worst = worst.max((rms - want).abs());
                if (rms - want).abs() > tolerance || (!with_file && peak >= 0.0) {
                    failed.push(format!(
                        "{cab:?} {variation} {name} {drive}: {rms:.2} dB, want {want}, peak {peak:.2}"
                    ));
                }
            }
        }
    }
    if print {
        println!("LOW worst {worst:.2} dB");
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// The tables are loaded when the first chain is built.
fn loaded_after_a_chain() -> bool {
    drop(Box::new(LayerFxChain::new(FS)));
    amp_drive_firmware_loaded()
}

/// Runs on a thread with a large stack: the FX chains are big values in a debug build.
fn with_a_large_stack(run: fn()) {
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn every_amp_and_drive_keeps_its_level_without_the_file_and_never_clips() {
    with_a_large_stack(check);
}

/// The fallback cabinets roll the bass off as the firmware ones do, so bass parts do not jump.
#[test]
fn low_and_mid_tones_and_a_bass_chord_do_not_jump_without_the_file() {
    with_a_large_stack(check_low);
}
