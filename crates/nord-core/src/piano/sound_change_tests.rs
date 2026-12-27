//! A new sound bank under sounding voices (`PianoLayer::replace_sound`).

use super::*;

fn sound(amplitude: f32) -> Arc<NpnoSound> {
    let pcm: Vec<f32> = (0..96_000)
        .map(|i| amplitude * (i as f32 * 0.03).sin())
        .collect();
    Arc::new(NpnoSound::new_synthetic("t", 60, &pcm, 48_000.0))
}

fn layer(bank: &Arc<NpnoSound>) -> PianoLayer {
    let mut p = PianoLayer::new(48_000.0);
    p.set_sound(Some(Arc::clone(bank)));
    p
}

fn render(p: &mut PianoLayer, frames: usize) -> Vec<[u32; 2]> {
    (0..frames)
        .map(|_| p.render_frame().map(f32::to_bits))
        .collect()
}

#[test]
fn a_sounding_note_keeps_its_bank_through_a_change_and_releases_from_it() {
    let (old, new) = (sound(0.5), sound(0.1));
    let (mut kept, mut changed) = (layer(&old), layer(&old));
    kept.note_on(60, 100);
    changed.note_on(60, 100);
    assert_eq!(render(&mut kept, 256), render(&mut changed, 256));
    changed.set_sound(Some(Arc::clone(&new)));
    assert_eq!(render(&mut kept, 2048), render(&mut changed, 2048));
    kept.note_off(60);
    changed.note_off(60);
    assert_eq!(render(&mut kept, 4096), render(&mut changed, 4096));
}

#[test]
fn a_new_note_plays_the_new_bank_and_a_second_change_ends_the_oldest_voices() {
    let (a, b, c) = (sound(0.5), sound(0.25), sound(0.1));
    let mut p = layer(&a);
    p.note_on(60, 100);
    p.set_sound(Some(Arc::clone(&b)));
    p.note_on(64, 100);
    let fresh = p
        .voices
        .iter()
        .find(|v| v.active && v.note == 64)
        .expect("the new note");
    assert!(!fresh.retired);
    p.set_sound(Some(Arc::clone(&c)));
    let sounding: Vec<u8> = p
        .voices
        .iter()
        .filter(|v| v.active)
        .map(|v| v.note)
        .collect();
    assert_eq!(sounding, [64]);
    // the first bank is let go; the second is held for the voice that reads it
    assert_eq!(Arc::strong_count(&a), 1);
    assert_eq!(Arc::strong_count(&b), 2);
}

#[test]
fn the_same_bank_again_and_the_legacy_switch() {
    let (a, b) = (sound(0.5), sound(0.1));
    let mut p = layer(&a);
    p.note_on(60, 100);
    p.set_sound(Some(Arc::clone(&a)));
    assert!(p.voices.iter().any(|v| v.active && !v.retired));
    p.cut_on_sound_change = true;
    p.set_sound(Some(b));
    assert!(!p.voices.iter().any(|v| v.active));
}
