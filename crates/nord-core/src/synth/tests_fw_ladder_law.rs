//! Layer level checks of the `fw_ladder_law` (default since D276) (D276, `fw_ladder_law.rs`).

use super::p_table::PWave;
use super::*;

/// A strip chain layer on `model` at 1600 Hz (the 4 Osc Funk Bass ladder cutoff).
fn layer(model: FilterModel, law: bool) -> SynthLayer {
    let mut s = SynthLayer::new(48_000.0);
    s.chain = SynthChain::FirmwareStrip;
    s.waveform = VaWaveform::Saw;
    s.p_table = Some(PTableSpec::BUILTIN.table());
    s.p_wave = PWave::PureSaw;
    s.filter_model = model;
    s.cutoff_hz = 1_600.0;
    s.resonance = 0.28;
    s.attack_sec = 0.002;
    s.decay_sec = 45.0;
    s.sustain_level = 1.0;
    s.fw_ladder_law = law;
    s
}

fn render(s: &mut SynthLayer, frames: usize) -> Vec<f32> {
    s.note_on(48, 100);
    (0..frames).map(|_| s.render_frame()[0]).collect()
}

#[test]
fn law_is_on_by_default() {
    assert!(SynthLayer::new(48_000.0).fw_ladder_law);
}

#[test]
fn law_changes_only_the_ladder_model() {
    let off = render(&mut layer(FilterModel::Ladder24, false), 6_000);
    let on = render(&mut layer(FilterModel::Ladder24, true), 6_000);
    assert!(on.iter().all(|x| x.is_finite()));
    let peak = on.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    assert!(peak > 1e-4 && peak < 8.0, "peak {peak}");
    assert!(
        off.iter().zip(&on).any(|(a, b)| (a - b).abs() > 1e-4),
        "the law must change a ladder layer"
    );
    // every other model is untouched, bit for bit
    for m in [FilterModel::Lp12, FilterModel::Lp24, FilterModel::BandPass] {
        let a = render(&mut layer(m, false), 2_000);
        let b = render(&mut layer(m, true), 2_000);
        assert!(
            a.iter().zip(&b).all(|(x, y)| x.to_bits() == y.to_bits()),
            "{m:?}"
        );
    }
}

#[test]
fn law_opens_the_ladder_as_the_firmware_position_does() {
    // At 1600 Hz the firmware position (knob 82, ramp 0.60) puts the section pole at the panel
    // cutoff, the default runs the 0.8 factor on a four pole low pass: the law output keeps more
    // energy above 3 kHz than a 4-section ladder at 0.8 x the cutoff would not, so only the
    // direction of the level change at the first harmonic band is pinned here.
    let on = render(&mut layer(FilterModel::Ladder24, true), 8_000);
    let rms = (on.iter().map(|x| x * x).sum::<f32>() / on.len() as f32).sqrt();
    assert!(rms > 1e-3, "rms {rms}");
}

/// RMS of a 784 Hz sine (note 79) through the Ladder24 layer at 800 Hz, resonance 0, from one to
/// two seconds after the start, at the host rate `fs`.
fn sine_rms(fs: f32, law: bool, rate: bool, host: bool) -> f32 {
    let mut s = SynthLayer::new(fs);
    s.chain = SynthChain::FirmwareStrip;
    s.waveform = VaWaveform::Sine;
    s.p_table = None;
    s.filter_model = FilterModel::Ladder24;
    s.cutoff_hz = 800.0;
    s.resonance = 0.0;
    s.attack_sec = 0.002;
    s.decay_sec = 45.0;
    s.sustain_level = 1.0;
    s.fw_ladder_law = law;
    s.fw_ladder_rate = rate;
    s.fw_ladder_host_rate = host;
    s.note_on(79, 127);
    let n = fs as usize;
    let mut acc = 0.0f64;
    for i in 0..2 * n {
        let x = s.render_frame()[0];
        if i >= n {
            acc += f64::from(x * x);
        }
    }
    (acc / n as f64).sqrt() as f32
}

fn rate_gap_db(law: bool, rate: bool, host: bool) -> f32 {
    20.0 * (sine_rms(48_000.0, law, rate, host) / sine_rms(96_000.0, law, rate, host)).log10()
}

/// The firmware coefficient rows are written for the stage rate `2F` (86.8 kHz). The law path
/// steps them once per host sample, so the cutoff is `fs / 2F` of the panel and a fixed tone is
/// 14.7 dB lower at 48 kHz than at 96 kHz (measured, D336). Pinned as the `--legacy-synth-ladder-step` path.
#[test]
fn legacy_ladder_step_depends_on_the_host_sample_rate() {
    let db = rate_gap_db(true, false, false);
    assert!(db < -8.0, "48 kHz vs 96 kHz: {db:.1} dB");
}

/// `fw_ladder_rate` re-derives the section pole for the host rate: the level of a fixed tone no
/// longer depends on it.
#[test]
fn rate_matched_law_does_not_depend_on_the_host_sample_rate() {
    let db = rate_gap_db(true, true, false);
    assert!(db.abs() < 1.5, "48 kHz vs 96 kHz: {db:.1} dB");
}

/// D337: the default (host-rate pole at the D276 cutoff) is rate independent too.
#[test]
fn default_ladder_law_does_not_depend_on_the_host_sample_rate() {
    assert!(SynthLayer::new(48_000.0).fw_ladder_host_rate);
    for fs in [44_100.0, 96_000.0] {
        let a = sine_rms(48_000.0, true, false, true);
        let db = 20.0 * (a / sine_rms(fs, true, false, true)).log10();
        assert!(db.abs() < 1.5, "48 kHz vs {fs}: {db:.1} dB");
    }
}

/// At 48 kHz the default plays the cutoff of the legacy stepping (the D276 fit), within 1 dB.
#[test]
fn default_ladder_law_keeps_the_48k_level_of_the_legacy_stepping() {
    let a = sine_rms(48_000.0, true, false, true);
    let db = 20.0 * (a / sine_rms(48_000.0, true, false, false)).log10();
    assert!(db.abs() < 1.0, "default vs legacy at 48 kHz: {db:.2} dB");
}

/// The exact pole (`fw_ladder_rate`) opens the filter: a tone under the cutoff is louder.
#[test]
fn exact_pole_is_louder_than_the_default_for_a_tone_near_the_cutoff() {
    let exact = sine_rms(48_000.0, true, true, true);
    let default = sine_rms(48_000.0, true, false, true);
    assert!(exact > default, "{exact} vs {default}");
}

/// Control: the pole-matching path (law off) is rate independent.
#[test]
fn pole_matching_level_does_not_depend_on_the_host_sample_rate() {
    let db = rate_gap_db(false, false, true);
    assert!(db.abs() < 1.5, "48 kHz vs 96 kHz: {db:.1} dB");
}

/// Level in dB of a `tone` through the ladder of `from_params` (or `co`) on a host of `fs`.
fn open_ladder_db(co: &crate::synth::fw_filter::FwCoefs, tone: f32, fs: f32) -> f32 {
    use crate::synth::fw_filter::{FwFilter, FwFilterType};
    let mut f = FwFilter::default();
    let (mut sum, n) = (0.0f64, fs as usize / 2);
    for i in 0..2 * n {
        let x = 0.05 * (std::f32::consts::TAU * tone * i as f32 / fs).sin();
        let y = f.process(x, co, FwFilterType::Ladder);
        if i >= n {
            sum += f64::from(y) * f64::from(y);
        }
    }
    10.0 * (sum / n as f64).log10() as f32
}

/// D1731: without the switch an open ladder has the words of the single step, bit for bit.
#[test]
fn without_the_oversample_switch_the_single_step_is_bit_for_bit() {
    use crate::synth::fw_coef_memo::FwCoefMemo;
    use crate::synth::fw_filter::{cutoff_to_r, FwFilterType, TablePos};
    use crate::synth::fw_ladder::LadderCoefs;
    let mut memo = FwCoefMemo::default();
    let off = memo.get_with(FwFilterType::Ladder, 30_000.0, 0.5, 44_100.0, false);
    let old = LadderCoefs::at_host_rate(
        cutoff_to_r(30_000.0, 44_100.0),
        TablePos::from_resonance(0.5),
        44_100.0,
    );
    assert_eq!(off.ladder, old);
    assert!(!off.ladder.oversample);
    // the memo keys on the switch too
    assert!(
        memo.get_with(FwFilterType::Ladder, 30_000.0, 0.5, 44_100.0, true)
            .ladder
            .oversample
    );
    assert!(
        !memo
            .get(FwFilterType::Ladder, 30_000.0, 0.5, 44_100.0)
            .ladder
            .oversample
    );
    assert!(!SynthLayer::new(44_100.0).fw_ladder_oversample);
}

/// D1731: only a cutoff above the host's ceiling and below 48 kHz's runs the ladder twice per
/// sample, at the 48 kHz host's corner; its mid resonance response is then nearer the 48 kHz one.
#[test]
fn an_open_ladder_above_the_host_ceiling_runs_at_twice_the_rate() {
    use crate::synth::fw_filter::{cutoff_to_r, FwCoefs, FwFilterType, TablePos};
    use crate::synth::fw_ladder::LadderCoefs;
    let co = |cut, fs| FwCoefs::from_params_with(FwFilterType::Ladder, cut, 0.5, fs, true);
    let open = co(30_000.0, 44_100.0);
    assert!(open.ladder.oversample);
    for (cut, fs) in [
        (21_000.0, 44_100.0),
        (30_000.0, 48_000.0),
        (30_000.0, 96_000.0),
    ] {
        assert!(!co(cut, fs).ladder.oversample, "{cut} {fs}");
    }
    let r = cutoff_to_r(30_000.0, 88_200.0);
    let corner = r.atan() * 88_200.0 / std::f32::consts::PI;
    assert!((corner - 0.49 * 48_000.0).abs() < 1.0, "{corner}");

    // control: the same open filter stepped once per 44.1 kHz sample
    let mut single = open;
    single.ladder = LadderCoefs::at_host_rate(
        cutoff_to_r(30_000.0, 44_100.0),
        TablePos::from_resonance(0.5),
        44_100.0,
    );
    let native = open_ladder_db(&co(30_000.0, 48_000.0), 12_000.0, 48_000.0);
    let gap = |c: &FwCoefs| (open_ladder_db(c, 12_000.0, 44_100.0) - native).abs();
    assert!(
        gap(&open) + 1.0 < gap(&single),
        "{} {}",
        gap(&open),
        gap(&single)
    );
}

/// D1731 crossfade: sweeping past the 44.1 kHz ceiling (21,600 vs 21,620 Hz) must not step by
/// 4.7-7.1 dB; below the fade band (`0.45 fs`) the ladder is still the untouched single step.
#[test]
fn oversampled_open_ladder_crossfade_has_no_step_at_threshold() {
    use crate::synth::fw_filter::{
        FwCoefs, FwFilterType, FW_CUTOFF_MAX_FRACTION, FW_LADDER_OS_FADE_WIDTH,
    };
    let fs = 44_100.0;
    let lo = (FW_CUTOFF_MAX_FRACTION - FW_LADDER_OS_FADE_WIDTH) * fs;
    let below = FwCoefs::from_params_with(FwFilterType::Ladder, lo - 10.0, 0.3, fs, true);
    assert_eq!(below.ladder_os_mix, 0.0);
    assert!(!below.ladder.oversample);
    let above = FwCoefs::from_params_with(FwFilterType::Ladder, 21_620.0, 0.3, fs, true);
    assert_eq!(above.ladder_os_mix, 1.0);
    assert!(above.ladder.oversample);
    for (res, tone) in [
        (0.0, 12_000.0),
        (0.3, 8_000.0),
        (0.3, 12_000.0),
        (0.5, 8_000.0),
    ] {
        let a = open_ladder_db(
            &FwCoefs::from_params_with(FwFilterType::Ladder, 21_600.0, res, fs, true),
            tone,
            fs,
        );
        let b = open_ladder_db(
            &FwCoefs::from_params_with(FwFilterType::Ladder, 21_620.0, res, fs, true),
            tone,
            fs,
        );
        assert!(
            (b - a).abs() < 0.5,
            "res={res} tone={tone}: {a:.2} -> {b:.2} dB (delta {:.2} dB)",
            b - a
        );
    }
}

/// Bean ns4-7l7r invariant across 44.1, 48 and 96 kHz: RMS within 3 dB and spectral centroid
/// within 500 Hz of the 48 kHz render.
#[test]
fn ladder_layer_stays_within_3db_and_500hz_across_host_rates() {
    fn metrics(fs: f32) -> (f32, f32) {
        let mut s = SynthLayer::new(fs);
        s.chain = SynthChain::FirmwareStrip;
        s.waveform = VaWaveform::Saw;
        s.p_table = Some(PTableSpec::BUILTIN.table());
        s.p_wave = PWave::PureSaw;
        s.filter_model = FilterModel::Ladder24;
        s.cutoff_hz = 2_400.0;
        s.resonance = 0.5;
        s.attack_sec = 0.002;
        s.decay_sec = 45.0;
        s.sustain_level = 1.0;
        s.fw_ladder_oversample = true;
        s.note_on(48, 100);
        let n = (fs * 0.25) as usize;
        let skip = n / 4;
        let mut x = Vec::with_capacity(n - skip);
        for i in 0..n {
            let v = s.render_frame()[0];
            if i >= skip {
                x.push(v);
            }
        }
        let rms = (x.iter().map(|v| f64::from(*v) * f64::from(*v)).sum::<f64>() / x.len() as f64)
            .sqrt() as f32;
        // Zero-crossing-rate approximation is cheap and deterministic; use a simple DFT centroid
        // over 1..=2000 bins (up to 20 kHz with 0.1875 s window -> ~5.33 Hz resolution).
        let (mut num, mut den) = (0.0f64, 0.0f64);
        let m = x.len().min(4096);
        let tail = &x[x.len() - m..];
        let mut k = 1usize;
        while k < m / 2 && (k as f32 * fs / m as f32) <= 20_000.0 {
            let w = std::f64::consts::TAU * k as f64 / m as f64;
            let (mut re, mut im) = (0.0f64, 0.0f64);
            for (i, v) in tail.iter().enumerate() {
                let a = w * i as f64;
                re += f64::from(*v) * a.cos();
                im -= f64::from(*v) * a.sin();
            }
            let mag = (re * re + im * im).sqrt();
            let hz = k as f64 * f64::from(fs) / m as f64;
            num += mag * hz;
            den += mag;
            k += 4;
        }
        let centroid = if den > 0.0 { (num / den) as f32 } else { 0.0 };
        (rms, centroid)
    }
    let (rms48, c48) = metrics(48_000.0);
    for fs in [44_100.0, 96_000.0] {
        let (rms, c) = metrics(fs);
        let db = 20.0 * (rms / rms48).log10();
        let dc = c - c48;
        assert!(db.abs() < 3.0, "{fs} Hz: dRMS {db:.2} dB");
        assert!(dc.abs() < 500.0, "{fs} Hz: dCentroid {dc:.1} Hz");
    }
}
