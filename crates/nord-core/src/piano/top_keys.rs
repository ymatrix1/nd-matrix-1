//! The keys without a damper at the top of an acoustic piano: letting one go, or lifting a pedal,
//! does not damp its note, which rings on with its own decay. The first such key is the sound's
//! byte `0x439`: 88 to 92 on the factory grands and uprights, 97 and 98 on the Wurlitzers, 90 on
//! one harpsichord, 109 (none) on every other sound.
//!
//! VERIFIED (ARM runs on Royal Grand 3D, byte 90, and Velvet Grand, byte 89,
//! `tools/arm_piano_top_keys.py`): a note-off of a key from the byte up writes nothing to the
//! note's own voice records, and a damper or sostenuto lift writes it no damping word; the keys
//! below get both. EMPIRICAL (LLE, White Grand and Astoria Grand, note 96): the note keeps sounding after
//! the key is let go, as the engine now does.
//!
//! ASSUMED: the bound is compared with the sounding key (Octave Shift included); no key-up sample
//! is played for such a key; PANIC, All Notes Off with no pedal down and a stored Undo / Redo
//! snapshot damp these notes. Under the damper pedal such a note counts as pedal held, so a
//! re-strike keeps it as it keeps any pedalled note (D282).

use super::{NpnoSound, PianoLayer};

/// The first key of `sound` without a damper, `None` for a sound without the firmware data.
pub(super) fn first_undamped(sound: Option<&NpnoSound>) -> Option<u8> {
    let key = sound?.firmware_level.as_ref()?.first_undamped_key();
    (key > 0).then_some(key)
}

impl PianoLayer {
    /// The first key without a damper of the current and of the retired sound, `None` while
    /// `firmware_top_undamped` is off.
    pub(super) fn undamped_bounds(&self) -> [Option<u8>; 2] {
        if !self.firmware_top_undamped {
            return [None; 2];
        }
        [
            first_undamped(self.sound.as_deref()),
            first_undamped(self.retired_sound.as_deref()),
        ]
    }

    /// Releases every note ringing without a damper whose key is not held (PANIC, All Notes Off,
    /// snapshots: each sends the note-offs first). A key still down stays. No allocation.
    pub(crate) fn damp_top_keys(&mut self) {
        self.damp_top_keys_where(|_| true);
    }

    /// Releases every key, for All Notes Off (`sound_off` false) or All Sound Off sent straight to
    /// the layer. All Notes Off leaves a note a pedal holds; All Sound Off damps it too.
    pub fn release_all_keys(&mut self, sound_off: bool) {
        for note in 0..128u8 {
            self.note_off(note);
        }
        if sound_off || !(self.damper_pedal_down || self.sostenuto_pedal_down) {
            self.damp_top_keys();
        }
    }

    /// Damps `note` if it rings without a damper and its key is not held: a host Choke, after the
    /// key release.
    pub fn damp_top_key(&mut self, note: u8) {
        self.damp_top_keys_where(|n| n == note);
    }

    fn damp_top_keys_where(&mut self, wanted: impl Fn(u8) -> bool) {
        let bounds = self.undamped_bounds();
        for v in &mut self.voices {
            let held = self.undamped_keys[usize::from(v.note.min(127))];
            if v.active
                && wanted(v.note)
                && !held
                && has_no_damper(bounds, v.retired, v.sounding_key)
            {
                v.releasing = true;
                v.sustained = false;
                v.sostenuto_held = false;
            }
        }
    }
}

/// `true` when a voice of `key` has no damper. `bounds` is [`PianoLayer::undamped_bounds`].
#[inline]
pub(super) fn has_no_damper(bounds: [Option<u8>; 2], retired: bool, key: u8) -> bool {
    bounds[usize::from(retired)].is_some_and(|first| key >= first)
}

/// A loop-free synthetic sound whose first undamped key is 90.
#[cfg(any(test, feature = "test-support"))]
pub fn synthetic_top_sound() -> std::sync::Arc<NpnoSound> {
    use super::npno_level::{set_res_facts, test_image, NpnoLevel};
    use std::sync::Arc;
    let mut image = test_image(60, &[(0, 0, 0)], 0);
    set_res_facts(&mut image, 90, 0);
    let mut sound = NpnoSound::new_synthetic("t", 60, &[0.2; 192_000], 48_000.0);
    sound.firmware_level = NpnoLevel::parse(&image).map(Arc::new);
    Arc::new(sound)
}

#[cfg(any(test, feature = "test-support"))]
impl PianoLayer {
    /// Voices of `note` sounding and not being released, for tests.
    pub fn ringing_voices(&self, note: u8) -> usize {
        self.voices
            .iter()
            .filter(|v| v.active && !v.is_release_sample && v.note == note && !v.releasing)
            .count()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    pub(crate) use super::synthetic_top_sound as top_sound;
    use super::*;

    fn layer() -> PianoLayer {
        let mut layer = PianoLayer::new(48_000.0);
        layer.set_sound(Some(top_sound()));
        layer.pedal_noise_enabled = false;
        layer
    }

    /// `true` when some voice of `note` is still held after the given action.
    fn rings(p: &PianoLayer, note: u8) -> bool {
        p.voices
            .iter()
            .any(|v| v.active && !v.is_release_sample && v.note == note && !v.releasing)
    }

    #[test]
    fn a_key_from_the_first_undamped_one_rings_on_after_release() {
        for (note, want) in [(89, false), (90, true), (96, true)] {
            let mut p = layer();
            p.note_on(note, 100);
            p.note_off(note);
            assert_eq!(rings(&p, note), want, "key {note}");
            assert!(
                !p.voices.iter().any(|v| v.active && v.is_release_sample),
                "no key-up sound on the synthetic piano"
            );
        }
        let mut old = layer();
        old.firmware_top_undamped = false;
        old.note_on(96, 100);
        old.note_off(96);
        assert!(!rings(&old, 96));
    }

    #[test]
    fn neither_pedal_lift_damps_it_but_panic_does() {
        for sostenuto in [false, true] {
            let mut p = layer();
            p.note_on(96, 100);
            p.note_on(60, 100);
            let pedal = |p: &mut PianoLayer, down| {
                if sostenuto {
                    p.set_sostenuto_pedal(down, 127);
                } else {
                    p.set_damper_pedal(down, 127);
                }
            };
            pedal(&mut p, true);
            p.note_off(96);
            p.note_off(60);
            pedal(&mut p, false);
            assert!(rings(&p, 96) && !rings(&p, 60), "sostenuto {sostenuto}");
            p.damp_top_keys();
            assert!(!rings(&p, 96));
        }
    }

    #[test]
    fn all_keys_off_damps_the_top_notes_and_under_a_pedal_only_for_sound_off() {
        for (pedal_down, sound_off, rings_on) in [
            (false, false, false),
            (true, false, true),
            (true, true, false),
        ] {
            let mut p = layer();
            p.set_damper_pedal(pedal_down, if pedal_down { 127 } else { 0 });
            p.note_on(96, 100);
            p.release_all_keys(sound_off);
            assert_eq!(
                p.ringing_voices(96) > 0,
                rings_on,
                "{pedal_down} {sound_off}"
            );
        }
    }

    #[test]
    fn damping_one_top_key_leaves_the_others() {
        let mut p = layer();
        for note in [96, 97] {
            p.note_on(note, 100);
            p.note_off(note);
        }
        p.damp_top_key(96);
        assert!(!rings(&p, 96) && rings(&p, 97));
    }

    #[test]
    fn damping_the_top_keys_leaves_a_held_key() {
        let mut p = layer();
        p.note_on(96, 100);
        p.note_on(97, 100);
        p.note_off(97);
        p.damp_top_keys();
        assert!(rings(&p, 96) && !rings(&p, 97));
    }

    /// The voices of `note`, the ones a re-strike damped left out.
    fn held(p: &PianoLayer, note: u8) -> usize {
        p.voices
            .iter()
            .filter(|v| v.active && !v.is_release_sample && v.note == note && !v.releasing)
            .count()
    }

    #[test]
    fn a_restrike_under_the_pedal_keeps_the_earlier_top_note() {
        let mut p = layer();
        p.set_damper_pedal(true, 127);
        p.note_on(96, 100);
        let one = held(&p, 96);
        p.note_off(96);
        p.note_on(96, 100);
        assert_eq!(held(&p, 96), 2 * one);
        // The lift damps neither: both ring on.
        p.note_off(96);
        p.set_damper_pedal(false, 0);
        assert_eq!(held(&p, 96), 2 * one);
    }

    #[test]
    fn a_sound_without_the_byte_damps_every_key() {
        let mut p = PianoLayer::new(48_000.0);
        p.note_on(96, 100);
        p.note_off(96);
        assert!(!rings(&p, 96));
        assert_eq!(first_undamped(None), None);
        assert!(!has_no_damper([None, Some(90)], false, 96));
        assert!(has_no_damper([None, Some(90)], true, 96));
    }
}
