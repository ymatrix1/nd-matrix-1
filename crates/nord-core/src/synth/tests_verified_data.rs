//! Tagged synth values against readings recorded from the firmware: committed data under
//! `docs/research/data` and the LLE readings of the research notes.

use super::fw_vibrato::depth_cents;
use super::gain_dezip::SY_FRAME_RATE_HZ;
use super::p_words::{words_for, GAIN_PER_P16, ORACLE_SUPER_ROW};
use super::VibratoMode;

#[test]
fn the_oracle_super_row_is_the_median_of_the_measured_gains() {
    let csv = include_str!("../../../../docs/research/data/synth-osc-gain-oracle.csv");
    let mut needed: Vec<f32> = csv
        .lines()
        .map(|l| l.split(',').collect::<Vec<_>>())
        .filter(|f| f[0].starts_with("Glow Chords Whl") || f[0].starts_with("Horizon Whl"))
        .filter(|f| f[1] == "super")
        .map(|f| f[10].parse().expect("needed_row_gain_u0"))
        .collect();
    assert_eq!(needed.len(), 2);
    needed.sort_by(f32::total_cmp);
    let median = (needed[0] + needed[1]) / 2.0;
    let row = GAIN_PER_P16 * 0.25 * median;
    assert!((ORACLE_SUPER_ROW - row).abs() < 0.005, "{row}");
}

#[test]
fn white_noise_has_the_saw_output_gain_word() {
    // PURE wave 6 is white noise, wave 2 the saw: `P[16]` of the captured ARM words.
    let noise = words_for(0, 6).expect("noise words").gain();
    assert_eq!(noise, 0.25);
    assert_eq!(noise, words_for(0, 2).expect("saw words").gain());
}

#[test]
fn vibrato_depth_matches_the_emulated_pitch_peaks() {
    // LLE peaks in cents at four stored amounts (`synth-vibrato-law.md` section 1).
    for (amount, peak) in [(5.0, 9.39), (10.0, 19.55), (25.0, 49.23), (50.0, 99.23)] {
        // 92 cents is the depth the engine stores for amount 50
        let stored = amount / 50.0 * 92.0;
        let got = depth_cents(VibratoMode::On, stored, 0.0);
        assert!(
            (got - peak).abs() < 0.03,
            "amount {amount}: {got} vs {peak}"
        );
    }
}

#[test]
fn the_glide_pass_is_two_sy_frames() {
    let src = include_str!("fw_glide.rs");
    let line = src
        .lines()
        .find(|l| l.starts_with("const PASSES_PER_SEC"))
        .expect("PASSES_PER_SEC");
    let expr = line.split(['=', ';']).nth(1).expect("value");
    let (rate, frames) = expr.split_once('/').expect("rate / frames");
    let value = |s: &str| s.trim().replace('_', "").parse::<f64>().expect("number");
    assert_eq!(value(frames), 2.0);
    assert!((value(rate) - f64::from(SY_FRAME_RATE_HZ)).abs() < 0.01);
}
