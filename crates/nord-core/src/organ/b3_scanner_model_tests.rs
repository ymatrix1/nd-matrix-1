//! The scanner-only model on the layer (the model itself needs the user's OS update file).

use super::*;
use crate::organ::b3_bass_fw::{real_image, synthetic_image};
use crate::organ::ScannerMode;

/// A held A4 on the 8 ft drawbar, vibrato type `mode`, with or without the model.
fn render(image: Option<&BassImage>, mode: ScannerMode, rate: f32) -> Vec<f32> {
    let mut o = OrganLayer::new(rate);
    o.rotary_enabled = false;
    o.key_click_enabled = false;
    o.percussion_enabled = false;
    o.drawbars = [0, 0, 8, 0, 0, 0, 0, 0, 0];
    o.scanner_mode = mode;
    o.set_b3_scanner_only_with(image.is_some(), image);
    o.note_on(69);
    (0..rate as usize / 2)
        .map(|_| o.render_frame()[0])
        .collect()
}

#[test]
fn a_synthetic_image_builds_no_model_and_changes_nothing() {
    let image = synthetic_image();
    let mut o = OrganLayer::new(48_000.0);
    o.set_b3_scanner_only_with(true, Some(&image));
    assert!(o.b3_scanner_only_on() && o.b3_scan.is_none());
    assert_eq!(o.b3_scan_type(), None);
    assert_eq!(o.b3_scan(0.25), 0.25);
    assert_eq!(
        render(Some(&image), ScannerMode::C3, 48_000.0),
        render(None, ScannerMode::C3, 48_000.0)
    );
}

#[test]
fn vibrato_off_is_the_default_render_and_on_replaces_the_native_scanner() {
    let Some(image) = real_image() else { return };
    let image = Some(&*image);
    assert_eq!(
        render(image, ScannerMode::Off, 48_000.0),
        render(None, ScannerMode::Off, 48_000.0)
    );
    let native = render(None, ScannerMode::V3, 48_000.0);
    let model = render(image, ScannerMode::V3, 48_000.0);
    assert_ne!(model, native);
    assert!(model.iter().all(|v| v.is_finite()));
    let peak = |x: &[f32]| x.iter().fold(0.0f32, |p, v| p.max(v.abs()));
    assert!(peak(&model) > 0.2 * peak(&native) && peak(&model) < 5.0 * peak(&native));
}

/// Pitch of `x` from its positive going zero crossings, per 25 ms window after 100 ms.
fn pitch_track(x: &[f32], rate: f32) -> Vec<f32> {
    let at: Vec<f32> = x
        .windows(2)
        .enumerate()
        .filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0)
        .map(|(i, w)| i as f32 - w[0] / (w[1] - w[0]))
        .collect();
    let window = (0.025 * rate) as usize;
    (4..x.len() / window)
        .filter_map(|k| {
            let inside: Vec<f32> = at
                .iter()
                .copied()
                .filter(|&t| t >= (k * window) as f32 && t < ((k + 1) * window) as f32)
                .collect();
            let (first, last) = (*inside.first()?, *inside.last()?);
            (inside.len() > 2).then(|| (inside.len() - 1) as f32 * rate / (last - first))
        })
        .collect()
}

#[test]
fn the_pitch_swing_grows_with_the_depth_at_both_rates() {
    let Some(image) = real_image() else { return };
    for rate in [48_000.0, DSP_FRAME_RATE as f32] {
        let swing = |mode| {
            let track = pitch_track(&render(Some(&image), mode, rate), rate);
            let max = track.iter().fold(f32::MIN, |a, &b| a.max(b));
            let min = track.iter().fold(f32::MAX, |a, &b| a.min(b));
            max - min
        };
        let (v1, v3) = (swing(ScannerMode::V1), swing(ScannerMode::V3));
        assert!(v1 > 2.0 && v3 > v1 + 3.0, "{rate}: V1 {v1} V3 {v3}");
    }
}
