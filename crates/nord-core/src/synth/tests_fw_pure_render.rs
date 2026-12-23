//! `SynthLayer::fw_pure_waves` through the whole layer render (strip chain).

use super::*;

fn render(category: u8, wave: u8, waveform: VaWaveform, on: bool, unison: u8) -> Vec<f32> {
    let mut s = SynthLayer::new(48_000.0);
    s.strip_stages = true;
    s.waveform = waveform;
    s.pure_wave = PureWave::from_category_wave(category, wave);
    s.pure_pulse_width = (waveform == VaWaveform::Pulse).then_some(0.33);
    s.unison = unison;
    s.fw_pure_waves = on;
    s.note_on(60, 100);
    (0..4_800).map(|_| s.render_frame()[0]).collect()
}

#[test]
fn every_ported_wave_reaches_the_render_and_unison_keeps_working() {
    for (cat, wave, shape) in [
        (0, 0, VaWaveform::Sine),
        (0, 1, VaWaveform::Triangle),
        (0, 4, VaWaveform::Pulse),
    ] {
        let off = render(cat, wave, shape, false, 0);
        let on = render(cat, wave, shape, true, 0);
        assert!(on.iter().any(|x| x.abs() > 1e-3), "{cat}/{wave} silent");
        assert_ne!(on, off, "{cat}/{wave}");
        assert_ne!(render(cat, wave, shape, true, 2), on, "unison {cat}/{wave}");
    }
}

#[test]
fn a_changed_panel_waveform_drops_the_firmware_wave() {
    let saw = |on| render(0, 0, VaWaveform::Saw, on, 0);
    assert_eq!(saw(true), saw(false));
}
