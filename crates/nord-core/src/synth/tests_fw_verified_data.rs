//! Tagged values against committed oracle data (`docs/research/data/`, no image needed).

use super::fw_cutoff_env::{fw_hz_of_r, FW_CUTOFF_KNOB0_HZ, FW_ENV_FULL_SEMITONES};
use super::fw_ladder_law::{knob_of_hz, ladder_position_of_hz, pole_hz_of_position};
use super::fw_ladder_tables::ROW2;
use super::*;
use serde_json::Value;

const ENV: &str = include_str!("../../../../docs/research/data/synth-cutoff-env-oracle.csv");
const TERMS: &str = include_str!("../../../../docs/research/data/synth-cutoff-terms-oracle.csv");
const COEFS: &str = include_str!("../../../../docs/research/data/synth-ladder-coef-table.csv");
const STAGE3: &str =
    include_str!("../../../../docs/research/data/synth-filter-t3-oracle-cases.json");

fn field(inputs: &str, key: &str) -> f64 {
    let v = inputs
        .split(' ')
        .find_map(|p| p.strip_prefix(key).and_then(|v| v.strip_prefix('=')))
        .unwrap();
    match v.strip_prefix("0x") {
        Some(hex) => f64::from(u32::from_str_radix(hex, 16).unwrap()) / 2_147_483_648.0,
        None => v.parse().unwrap(),
    }
}

#[test]
fn clip_is_the_saturation_value_of_the_oracle_tap() {
    let top = ENV
        .lines()
        .filter(|l| l.starts_with("env,"))
        .map(|l| l.split(',').nth(4).unwrap().parse::<f32>().unwrap())
        .fold(0.0, f32::max);
    assert!((top - FW_R_CLIP).abs() < 1e-6, "{top}");
}

#[test]
fn every_env_row_follows_the_full_scale_semitones_times_w7() {
    let mut n = 0;
    for l in TERMS.lines().filter(|l| l.starts_with("env,")) {
        let f: Vec<&str> = l.split(',').collect();
        let (w7, f4) = (field(f[3], "w7"), field(f[3], "F-4"));
        // `FW_ENV_FULL_SEMITONES` is the value at the image default `w7 = 127 / 128`
        let got = f64::from(FW_ENV_FULL_SEMITONES) * (w7 / (127.0 / 128.0)) * f4;
        let want: f64 = f[4].parse().unwrap();
        assert!((got - want).abs() < 0.01, "{l}: {got}");
        n += 1;
    }
    assert_eq!(n, 6);
}

#[test]
fn ladder_knob_and_position_invert_the_oracle_coefficients() {
    let mut base = 0;
    for l in ENV.lines().filter(|l| l.starts_with("base,")) {
        let f: Vec<&str> = l.split(',').collect();
        let (knob, r): (f32, f32) = (f[1].parse().unwrap(), f[4].parse().unwrap());
        if knob > 114.0 {
            continue;
        }
        let got = knob_of_hz(fw_hz_of_r(r));
        assert!((got - knob).abs() < 0.01, "knob {knob}: {got}");
        base += 1;
    }
    assert_eq!(base, 20);
    let mut ladder = 0;
    for l in TERMS.lines().filter(|l| l.starts_with("r_law,")) {
        let f: Vec<&str> = l.split(',').collect();
        if f[2] != "ladder" {
            continue;
        }
        let knob = field(f[3], "knob") as f32;
        let hz = FW_CUTOFF_KNOB0_HZ * (knob / 12.0).exp2();
        let (got, want) = (ladder_position_of_hz(hz), f[4].parse::<f32>().unwrap());
        assert!(
            (got / want - 1.0).abs() < 0.006,
            "knob {knob}: {got} {want}"
        );
        ladder += 1;
    }
    assert_eq!(ladder, 4);
}

#[test]
fn pole_hz_is_the_log_of_the_committed_row_2() {
    let mut n = 0;
    for l in COEFS.lines().skip(1) {
        let f: Vec<&str> = l.split(',').collect();
        let i: usize = f[0].parse().unwrap();
        let word = u32::from_str_radix(f[3].trim_start_matches("0x"), 16).unwrap();
        assert_eq!(ROW2[i], word, "row 2 word {i}");
        let c = f64::from(f32::from_bits(word));
        // above position 0.95 the row turns positive and there is no pole frequency to name
        if i > 126 || c >= 0.0 {
            continue;
        }
        let want = -(-c).ln() / std::f64::consts::TAU * 2.0 * f64::from(SY_FRAME_RATE_HZ);
        let got = f64::from(pole_hz_of_position(i as f32 / 128.0));
        assert!((got / want - 1.0).abs() < 1e-3, "{i}: {got} {want}");
        n += 1;
    }
    assert!(n >= 120, "{n}");
}

/// The stored rate knobs reach the records as index `knob - 64` (the top byte of the word the ARM
/// writes, pinned to the capture in `fw_knob_laws`), checked on the settled tables where no plateau
/// hides an off-by-one.
#[test]
fn knob_records_read_the_index_of_the_strip_word() {
    use super::fw_env_settled::{settled_attack_coeff, settled_decay_release_coeff};
    for k in 0..127u8 {
        let knobs = EnvKnobs {
            attack: k,
            decay: k,
            release: k,
        };
        let r = StripEnvRecords::from_knobs_with(knobs, 0.0, SETTLED_TABLES);
        let index = f32::from(k) - 64.0;
        assert_eq!(r.attack.b, settled_attack_coeff(index), "knob {k}");
        assert_eq!(r.decay.a, settled_decay_release_coeff(index), "knob {k}");
        assert_eq!(r.release.a, settled_decay_release_coeff(index), "knob {k}");
    }
}

/// Peak and -3 dB frequencies (cycles per sample) the oracle run of stage `0x12566E` gave at
/// table position 64, `docs/research/synth-stage-equations.md` section 3.2.
#[test]
fn cutoff_to_r_places_the_oracle_peak_and_corner() {
    const FS: f32 = 48_000.0;
    let pos = TablePos { idx: 64, fr: 0.0 };
    for (r, peak_f, corner_f) in [(0.3f32, 0.0809, 0.1199), (0.1, 0.0275, 0.0417)] {
        let hz = FS * r.atan() / std::f32::consts::PI;
        let got_r = cutoff_to_r(hz, FS);
        assert!((got_r / r - 1.0).abs() < 1e-5, "{got_r}");
        let co = FwCoefs::new(FwFilterType::Lp4, got_r, pos);
        let mut f = FwFilter::default();
        let h: Vec<f64> = (0..4096)
            .map(|i| {
                let x = if i == 0 { 1.0 } else { 0.0 };
                f64::from(f.process(x, &co, FwFilterType::Lp4))
            })
            .collect();
        let mag = |cyc: f64| {
            let (mut re, mut im) = (0.0, 0.0);
            for (n, v) in h.iter().enumerate() {
                let w = std::f64::consts::TAU * cyc * n as f64;
                re += v * w.cos();
                im += v * w.sin();
            }
            re.hypot(im)
        };
        let grid: Vec<(f64, f64)> = (100..2000)
            .map(|k| (k as f64 * 1e-4, mag(k as f64 * 1e-4)))
            .collect();
        let peak = grid
            .iter()
            .copied()
            .fold((0.0, 0.0), |a, b| if b.1 > a.1 { b } else { a });
        assert!((peak.0 - peak_f).abs() < 2e-4, "R {r}: peak {}", peak.0);
        let level = mag(0.0) / std::f64::consts::SQRT_2;
        let corner = grid.iter().find(|g| g.0 > peak.0 && g.1 < level).unwrap().0;
        assert!((corner - corner_f).abs() < 2e-4, "R {r}: corner {corner}");
    }
}

/// The stage takes `R` (frame `-30`) and the position word (`-28`); the six coefficient words of
/// the recorded oracle calls come out of `FwCoefs::new` for those two inputs.
#[test]
fn stage3_coefficients_from_r_equal_the_oracle_words() {
    let doc: Value = serde_json::from_str(STAGE3).unwrap();
    let cases = doc["cases"].as_array().unwrap();
    assert!(cases.len() >= 6);
    for case in cases {
        let word = |k: &str| case[k].as_u64().unwrap() as u32;
        let r = f32::from_bits(word("w_r"));
        let pos = TablePos::from_word(word("w_pos"));
        let co = FwCoefs::new(FwFilterType::Stage3, r, pos).stage3;
        let got = [co.h, co.g, co.v, co.kc, co.x1x2, co.x2];
        let want = case["oracle"]["lanes"][0]["coefs"].as_array().unwrap();
        for (k, (g, w)) in got.iter().zip(want).enumerate() {
            let w = f32::from_bits(w.as_u64().unwrap() as u32);
            assert!((g - w).abs() <= 3e-6 * w.abs().max(1.0), "{k}: {g} {w}");
        }
    }
}
