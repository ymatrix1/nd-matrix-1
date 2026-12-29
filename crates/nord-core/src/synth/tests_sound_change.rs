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
fn a_legato_note_after_a_change_plays_the_new_bank() {
    let (old, new) = (bank(0.5), bank(0.1));
    let mut s = layer(&old);
    s.mono = true;
    s.legato = true;
    s.note_on(60, 100);
    render(&mut s, 256);
    s.load_sample(Some(new));
    s.note_on(64, 100);
    let playing = s.voices.iter().find(|v| v.active && v.note == 64);
    assert!(playing.is_some_and(|v| v.gate && !v.retired));
}

fn gated(s: &SynthLayer) -> Vec<u8> {
    let gated = s.voices.iter().filter(|v| v.active && v.gate);
    gated.map(|v| v.note).collect()
}

#[test]
fn a_key_released_after_a_change_to_an_arpeggio_releases_the_carried_voice() {
    let mut s = layer(&bank(0.5));
    s.note_on(60, 100);
    render(&mut s, 256);
    s.load_sample(Some(bank(0.1)));
    s.arp_mode = ArpMode::Up;
    render(&mut s, 256);
    s.note_off(60);
    render(&mut s, 256);
    assert!(gated(&s).is_empty(), "{:?}", gated(&s));
}

#[test]
fn a_key_held_while_the_arpeggiator_is_switched_on_still_releases_its_voice() {
    let mut s = SynthLayer::new(48_000.0);
    s.note_on(60, 100);
    render(&mut s, 256);
    s.arp_mode = ArpMode::Up;
    render(&mut s, 256);
    s.note_off(60);
    render(&mut s, 256);
    assert!(gated(&s).is_empty(), "{:?}", gated(&s));
}

#[test]
fn switching_the_arpeggiator_away_releases_its_transposed_notes() {
    for after in [ArpMode::Off, ArpMode::Gate] {
        let mut s = SynthLayer::new(48_000.0);
        s.arp_mode = ArpMode::Down;
        s.arp_octave_range = 2;
        s.note_on(60, 100);
        let above = (0..96_000).any(|_| {
            s.render_frame();
            gated(&s).contains(&72)
        });
        assert!(above, "no note above the key");
        s.arp_mode = after;
        render(&mut s, 256);
        s.note_off(60);
        render(&mut s, 256);
        assert!(gated(&s).is_empty(), "{after:?}: {:?}", gated(&s));
    }
}

#[test]
fn switching_the_arpeggiator_away_keeps_the_notes_of_held_keys() {
    for (before, keys) in [(ArpMode::Up, &[60][..]), (ArpMode::Poly, &[60, 64, 67])] {
        for after in [ArpMode::Off, ArpMode::Gate] {
            let mut s = SynthLayer::new(48_000.0);
            s.arp_mode = before;
            keys.iter().for_each(|&k| s.note_on(k, 100));
            let sounding = (0..96_000).any(|_| {
                s.render_frame();
                gated(&s).len() == keys.len()
            });
            assert!(sounding, "{before:?}: the arpeggio sounds");
            s.arp_mode = after;
            render(&mut s, 256);
            let mut kept = gated(&s);
            kept.sort_unstable();
            assert_eq!(kept, keys, "{before:?} to {after:?}");
            keys.iter().for_each(|&k| s.note_off(k));
            render(&mut s, 256);
            assert!(gated(&s).is_empty(), "{before:?} to {after:?}");
        }
    }
}

#[test]
fn a_key_struck_before_the_frame_that_switches_the_arpeggiator_away_sounds() {
    let mut s = SynthLayer::new(48_000.0);
    s.arp_mode = ArpMode::Up;
    s.note_on(60, 100);
    render(&mut s, 256);
    s.note_off(60);
    s.arp_mode = ArpMode::Off;
    s.note_on(60, 100);
    render(&mut s, 256);
    assert!(gated(&s).contains(&60), "{:?}", gated(&s));
}
