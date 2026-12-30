//! The String Res switch must be audible: the engine renders the same keys with it on and off
//! and the difference is measured against the struck note. Synthetic piano and tables, so it
//! runs in CI without vendor files (bean `ns4-v4ea`, issue 1977).

use super::tests::layer;
use crate::engine::Stage4Engine;
use crate::midi::MidiEvent;

/// EMPIRICAL: floor of `on - off` in dB against the struck note alone, 180 ms after the strike.
/// The LLE puts the firmware's String Res signal at -28 to -18 dB with one held key on four
/// factory pianos (`tools/lle_piano_resonance_compare.py`, research note
/// `piano-resonance-voices.md` s11); the floor is 12 dB under the quietest of those.
const AUDIBLE_DB: f64 = -40.0;
/// Frames between the held key and the strike, and the frames compared after it (180 ms).
const HELD: usize = 14_400;
const WINDOW: usize = 8_640;

fn note_on(engine: &mut Stage4Engine, note: u8) {
    engine.handle_midi(MidiEvent::NoteOn {
        channel: 0,
        note,
        velocity: 90,
    });
}

/// Left channel of the window after a strike of key 60, key 48 held before it if `held`.
fn render(string_res: bool, firmware_voices: bool, held: bool) -> Vec<f32> {
    let mut engine = Box::new(Stage4Engine::new(48_000.0));
    *engine.piano_a = layer(0);
    engine.piano_a.pedal_noise_enabled = false;
    engine.piano_a.string_resonance_enabled = string_res;
    engine.piano_a.firmware_resonance_voices = firmware_voices;
    let (mut left, mut right) = (vec![0.0f32; HELD], vec![0.0f32; HELD]);
    if held {
        note_on(&mut engine, 48);
    }
    engine.process_block(&mut left, &mut right);
    note_on(&mut engine, 60);
    let (mut left, mut right) = (vec![0.0f32; WINDOW], vec![0.0f32; WINDOW]);
    engine.process_block(&mut left, &mut right);
    left
}

/// `on - off` in dB against the struck note alone.
fn switch_level_db(firmware_voices: bool) -> f64 {
    let on = render(true, firmware_voices, true);
    let off = render(false, firmware_voices, true);
    let strike = render(false, firmware_voices, false);
    let energy = |x: &mut dyn Iterator<Item = f32>| x.map(|s| f64::from(s).powi(2)).sum::<f64>();
    let reference = energy(&mut strike.iter().copied());
    assert!(reference > 0.0, "the piano is silent");
    let difference = energy(&mut on.iter().zip(&off).map(|(a, b)| a - b));
    10.0 * (difference / reference).max(1e-30).log10()
}

#[test]
fn string_res_is_audible_with_the_firmware_voices() {
    let db = switch_level_db(true);
    assert!(db > AUDIBLE_DB, "String Res changes only {db:.1} dB");
}

/// The known gap: without `--firmware-piano-resonance-voices` (or without an OS update file)
/// the switch runs the modal resonators, which stay under the floor. It fails once the default
/// becomes audible; then move the floor check above to the default.
#[test]
fn string_res_stays_under_the_floor_by_default_known_gap() {
    let db = switch_level_db(false);
    assert!(db < AUDIBLE_DB, "now {db:.1} dB: the gap is closed");
}
