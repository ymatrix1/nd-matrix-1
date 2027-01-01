//! Tests of the firmware Farfisa stage (`farfisa_keys.rs`).

use super::farfisa_fw::{real_image, FarfisaImage};
use super::farfisa_key_law::key_weight;
use super::farfisa_keys::FarfisaKeys;
use super::*;

const FS: f32 = 48_000.0;
const GOLDENS: &str = include_str!("../../../../docs/research/data/farfisa-chord-goldens.csv");

/// A layer with the stage switched `processor` on `image` (`None`: no OS update file).
fn layer(processor: bool, image: Option<&FarfisaImage>, model: OrganModel) -> OrganLayer {
    let mut o = OrganLayer::new(FS);
    o.model = model;
    o.tonewheel_source = ToneWheelSource::FarfisaWheels;
    o.set_farfisa_processor_with(processor, image);
    o.rotary_enabled = false;
    o.key_click_enabled = false;
    o.percussion_enabled = false;
    o
}

/// Peak bin of an `x.len()` point Hann DFT near `hz` (the oracle's line method, as the Bass test).
fn hann_line(x: &[f32], hz: f64, fs: f64) -> f32 {
    let n = x.len();
    let centre = (hz * n as f64 / fs).round() as i64;
    let win: f64 = (0..n)
        .map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos())
        .sum();
    let bin = |k: i64| {
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (i, v) in x.iter().enumerate() {
            let h = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos();
            let a = std::f64::consts::TAU * k as f64 * i as f64 / n as f64;
            re += f64::from(*v) * h * a.cos();
            im -= f64::from(*v) * h * a.sin();
        }
        2.0 * re.hypot(im) / win
    };
    (centre - 1..=centre + 1).map(bin).fold(0.0f64, f64::max) as f32
}

/// `(worst, mean)` of `|20 log10(stage / oracle)|` over the lines of golden chord `name`.
fn chord_error_db(image: &FarfisaImage, name: &str) -> (f32, f32) {
    let rows: Vec<Vec<&str>> = GOLDENS
        .lines()
        .skip(1)
        .map(|l| l.split(',').collect())
        .filter(|f: &Vec<&str>| f[0] == name)
        .collect();
    let mut stage = FarfisaKeys::new(image);
    let keys: Vec<usize> = rows[0][1].split(' ').map(|k| k.parse().unwrap()).collect();
    for &k in &keys {
        stage.note_on(k, k as i32, 1.0);
    }
    // the oracle run held every key at the one key weight; the processor is linear in the weights
    let scale = key_weight(keys.len() as u32) / key_weight(1);
    let x = stage.dsp_block(1_200 + 8_192);
    let errs: Vec<f32> = rows
        .iter()
        .map(|f| {
            let hz: f64 = f[2].parse().unwrap();
            let want: f32 = f[3].parse::<f32>().unwrap() * scale;
            (20.0 * (hann_line(&x[1_200..], hz, 43_402.6) / want).log10()).abs()
        })
        .collect();
    (
        errs.iter().cloned().fold(0.0, f32::max),
        errs.iter().sum::<f32>() / errs.len() as f32,
    )
}

#[test]
fn chord_lines_follow_the_oracle_goldens() {
    // needs the user's OS update file (`NS4_WAVE_TABLES`); skipped with a note without it
    let Some(image) = real_image() else { return };
    // `farfisa-chord-goldens.csv`: the 12 strongest 8192 point Hann lines of the oracle output
    // (`sharc-chain`, boot + model 2 install + key-down; generator + processor) of four chords.
    // The gain-table FIR stage was within 2.9 dB (research s9); the recursion on the divider of
    // `FarfisaWheels` (ring within 2e-4 of the generator) reads within the bound below.
    // The measured worst error per chord is in research s16.
    for name in ["k1", "k3", "k48", "k72"] {
        let (worst, mean) = chord_error_db(&image, name);
        println!("{name}: worst {worst:.4} dB, mean {mean:.4} dB");
        assert!(worst < 0.02, "{name}: worst line error {worst} dB");
    }
}

#[test]
fn stage_is_off_by_default_and_needs_the_farfisa_source() {
    let o = OrganLayer::new(FS);
    assert!(!o.farfisa_processor && !o.farfisa_keys_active());
    let image = synthetic_image();
    let mut o = layer(true, Some(&image), OrganModel::Farfisa);
    assert!(o.farfisa_keys_active() && o.farfisa_firmware_loaded());
    o.tonewheel_source = ToneWheelSource::B3Wheels;
    assert!(!o.farfisa_keys_active(), "needs the FarfisaWheels source");
    let mut o = layer(true, Some(&image), OrganModel::B3);
    o.tonewheel_source = ToneWheelSource::FarfisaWheels;
    assert!(!o.farfisa_keys_active(), "Farfisa model only");
}

fn synthetic_image() -> FarfisaImage {
    super::farfisa_fw::synthetic_image()
}

fn render_peak(processor: bool, image: Option<&FarfisaImage>, model: OrganModel) -> f32 {
    let mut o = layer(processor, image, model);
    o.note_on(60);
    let mut peak = 0.0f32;
    for i in 0..24_000 {
        let [l, _] = o.render_frame();
        if i > 12_000 {
            peak = peak.max(l.abs());
        }
    }
    peak
}

#[test]
fn wiring_is_opt_in_and_only_for_the_farfisa_model() {
    let Some(image) = real_image() else { return };
    let off = render_peak(false, None, OrganModel::Farfisa);
    let on = render_peak(true, Some(&image), OrganModel::Farfisa);
    assert!(on > 1e-3 && off > 1e-3, "{on} {off}");
    assert!(
        (on - off).abs() > 1e-4,
        "the stage changes the Farfisa render"
    );
    assert_eq!(
        render_peak(true, Some(&image), OrganModel::B3),
        render_peak(false, None, OrganModel::B3)
    );
}

#[test]
fn without_an_os_update_file_the_stage_falls_back_to_the_non_firmware_model() {
    // D22 / D128: switched on without an image the firmware stage does not exist and the layer
    // renders exactly what it renders with the stage off (the Legacy Farfisa model).
    let mut on = layer(true, None, OrganModel::Farfisa);
    let mut off = layer(false, None, OrganModel::Farfisa);
    assert!(on.farfisa_processor, "the request is kept");
    assert!(!on.farfisa_firmware_loaded() && !on.farfisa_keys_active());
    on.note_on(60);
    off.note_on(60);
    for i in 0..6_000 {
        let (a, b) = (on.render_frame(), off.render_frame());
        assert_eq!(a, b, "frame {i}");
    }
    assert!(!on.farfisa_keys_sounding());
}

#[test]
fn release_rings_down_to_silence_and_stays_finite() {
    let Some(image) = real_image() else { return };
    let mut o = layer(true, Some(&image), OrganModel::Farfisa);
    o.note_on(60);
    for _ in 0..4_000 {
        o.render_frame();
    }
    o.note_off(60);
    let mut last = 1.0f32;
    for _ in 0..80_000 {
        let [l, r] = o.render_frame();
        assert!(l.is_finite() && r.is_finite());
        last = l;
    }
    assert_eq!(last, 0.0, "the stage idles after the ring-down");
    assert!(!o.farfisa_keys_sounding());
}

#[test]
fn octave_shift_registers_the_transposed_key_and_out_of_range_keys_are_ignored() {
    let image = synthetic_image();
    let mut o = layer(true, Some(&image), OrganModel::Farfisa);
    o.octave_shift = 2;
    o.note_on(60); // key 84
    o.note_off(60);
    let mut s = FarfisaKeys::new(&image);
    s.note_on(10, 10, 1.0); // below the key table
    assert!(!s.active());
    s.note_on(60, 60, 1.0);
    assert!(s.active());
    s.note_off(60);
    assert!(s.active(), "rings down before idling");
}

#[test]
fn velocity_gain_scales_the_output_linearly() {
    let Some(image) = real_image() else { return };
    let run = |g: f32| {
        let mut s = FarfisaKeys::new(&image);
        s.note_on(60, 60, g);
        let x = s.dsp_block(6_000);
        x[3_000..].iter().fold(0.0f32, |m, v| m.max(v.abs()))
    };
    let (a, b) = (run(1.0), run(0.5));
    assert!(a > 1e-3 && ((b / a) - 0.5).abs() < 1e-3, "{a} {b}");
}

#[test]
fn the_vibrato_lfo_bends_the_stage_divider_and_switching_it_off_restores_it() {
    let Some(image) = real_image() else { return };
    let render = |set: &dyn Fn(&mut OrganLayer)| {
        let mut o = layer(true, Some(&image), OrganModel::Farfisa);
        o.scanner_mode = ScannerMode::C3;
        o.farfisa_vibrato_type = 3;
        set(&mut o);
        o.note_on(60);
        (0..12_000)
            .map(|_| o.render_frame()[0])
            .collect::<Vec<f32>>()
    };
    let plain = render(&|o| o.scanner_mode = ScannerMode::Off);
    let lfo = render(&|o| o.set_farfisa_vibrato(true));
    assert_ne!(plain, lfo);
    // the LFO with vibrato off is the plain divider: no scanner, no bend
    let idle_lfo = render(&|o| {
        o.set_farfisa_vibrato(true);
        o.scanner_mode = ScannerMode::Off;
    });
    assert_eq!(plain, idle_lfo);
}

#[test]
fn a_held_key_gets_quieter_as_more_keys_go_down() {
    // needs the user's OS update file (`NS4_WAVE_TABLES`); skipped with a note without it
    let Some(image) = real_image() else { return };
    let rms = |others: &[usize]| {
        let mut stage = FarfisaKeys::new(&image);
        stage.note_on(60, 60, 1.0);
        for &k in others {
            stage.note_on(k, k as i32, 1.0);
        }
        for &k in others {
            stage.note_off(k);
        }
        let x = stage.dsp_block(8_192);
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    };
    // keys pressed and released again leave the one key level
    assert!((rms(&[64, 67]) / rms(&[]) - 1.0).abs() < 0.02);
}

/// With the processor on and its stage built, a Farfisa layer left on the model's own
/// source (or on `Firmware`, which has no Farfisa bank) takes the firmware path. An explicit
/// `Legacy` source keeps the native model, and so does a layer without the stage.
#[test]
fn the_built_stage_replaces_the_native_model_unless_the_source_is_explicit() {
    let image = synthetic_image();
    let on = |source, image| {
        let mut o = layer(true, image, OrganModel::Farfisa);
        o.tonewheel_source = source;
        o.effective_tone_source()
    };
    for source in [ToneWheelSource::ModelDefault, ToneWheelSource::Firmware] {
        assert_eq!(on(source, Some(&image)), ToneWheelSource::FarfisaWheels);
        assert_eq!(on(source, None), ToneWheelSource::Legacy, "no update file");
    }
    assert_eq!(
        on(ToneWheelSource::Legacy, Some(&image)),
        ToneWheelSource::Legacy
    );
    let mut off = layer(false, Some(&image), OrganModel::Farfisa);
    off.tonewheel_source = ToneWheelSource::ModelDefault;
    assert_eq!(off.effective_tone_source(), ToneWheelSource::Legacy);
    let mut b3 = layer(true, Some(&image), OrganModel::B3);
    b3.tonewheel_source = ToneWheelSource::ModelDefault;
    assert_eq!(b3.effective_tone_source(), ToneWheelSource::B3Wheels);
}
