//! A new sample bank under sounding voices (`SynthLayer::replace_sample`).

use super::*;
use std::sync::Arc;

fn bank(amplitude: f32) -> Arc<SynthSampleSound> {
    let pcm: Vec<f32> = (0..96_000)
        .map(|i| amplitude * (i as f32 * 0.03).sin())
        .collect();
    Arc::new(SynthSampleSound::new_synthetic(
        "t", 60, &pcm, 48_000.0, None, 0,
    ))
}

fn layer(sound: &Arc<SynthSampleSound>) -> SynthLayer {
    let mut s = SynthLayer::new(48_000.0);
    s.osc_mode = SynthOscMode::Sample;
    s.load_sample(Some(Arc::clone(sound)));
    s
}

fn render(s: &mut SynthLayer, frames: usize) -> Vec<[u32; 2]> {
    (0..frames)
        .map(|_| s.render_frame().map(f32::to_bits))
        .collect()
}

#[test]
fn a_sounding_sample_note_keeps_its_bank_through_a_change() {
    let (old, new) = (bank(0.5), bank(0.1));
    let (mut kept, mut changed) = (layer(&old), layer(&old));
    kept.note_on(60, 100);
    changed.note_on(60, 100);
    assert_eq!(render(&mut kept, 256), render(&mut changed, 256));
    changed.load_sample(Some(new));
    assert_eq!(render(&mut kept, 2048), render(&mut changed, 2048));
    kept.note_off(60);
    changed.note_off(60);
    assert_eq!(render(&mut kept, 2048), render(&mut changed, 2048));
}

#[test]
fn it_stays_a_sample_voice_when_the_layer_turns_analog() {
    let old = bank(0.5);
    let mut s = layer(&old);
    s.note_on(60, 100);
    render(&mut s, 256);
    s.load_sample(None);
    s.osc_mode = SynthOscMode::Analog;
    let heard = render(&mut s, 2048);
    assert!(heard.iter().any(|f| f32::from_bits(f[0]).abs() > 0.01));
    assert!(s.voices.iter().any(|v| v.active && v.retired));
}

#[test]
fn voices_that_play_no_sample_end_and_so_does_everything_under_the_legacy_switch() {
    let mut s = SynthLayer::new(48_000.0);
    s.load_sample(Some(bank(0.5)));
    s.note_on(60, 100);
    s.load_sample(Some(bank(0.3)));
    assert!(!s.voices.iter().any(|v| v.active), "an analog voice");
    let mut s = layer(&bank(0.5));
    s.note_on(60, 100);
    s.cut_on_sound_change = true;
    s.load_sample(Some(bank(0.1)));
    assert!(!s.voices.iter().any(|v| v.active));
}

#[test]
fn a_mono_legato_note_after_the_change_plays_the_new_bank() {
    for legato in [false, true] {
        let mut s = layer(&bank(0.5));
        s.mono = true;
        s.legato = legato;
        s.note_on(60, 100);
        render(&mut s, 256);
        s.load_sample(Some(bank(0.1)));
        s.note_on(64, 100);
        let sounding: Vec<(u8, bool)> = s
            .voices
            .iter()
            .filter(|v| v.active && v.gate)
            .map(|v| (v.note, v.retired))
            .collect();
        assert_eq!(sounding, [(64, false)], "legato {legato}");
    }
}
