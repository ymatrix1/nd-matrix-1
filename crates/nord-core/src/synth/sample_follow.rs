//! How a `SAMPLES` voice follows its pitch after note on, with `sample_pitch_fw`: glide, legato and
//! vibrato move the playback step, and a Mono / Legato voice moves between octave slots.
//!
//! VERIFIED (LLE, `tools/sample_follow_check.py`, `docs/research/sample-pitch-census.md`): a
//! Legato note sends the SY chip nothing new, only the pitch of the voice moves; Mono and Legato
//! load four zones an octave apart at note on and play the one nearest the sounding pitch. A slot
//! that does not play reads one source frame per SY frame from note on, and a change of slot is a
//! linear ramp (`docs/research/synth-sample-slot-fade.md`).

use super::fw_fm::voice::F_SY;
use super::sample_slot::{switch_zone, Fade, SlotReads};
use super::voice::SynthVoice;
use super::SynthSampleSound;

/// The keys whose zones a Mono / Legato voice loads for a note on `key` (layer octave included):
/// the pitch class in the four octaves from MIDI 48, and a key outside `48..96` takes the end of
/// the ladder on its side.
///
/// VERIFIED (LLE, `tools/sample_follow_check.py`): first keys 30, 36, 48, 55, 96 and 100 of one
/// program.
pub(super) fn slot_keys(key: u8) -> [u8; 4] {
    let pc = key % 12;
    if key < 48 {
        [key, key + 12, key + 24, 84 + pc]
    } else if key < 96 {
        [48 + pc, 60 + pc, 72 + pc, 84 + pc]
    } else {
        [key - 36, key - 24, key - 12, key]
    }
}

/// The slot a voice plays `above` semitones over its first slot's key: the nearest octave, a
/// half-way pitch (6 semitones) staying in the lower one.
///
/// VERIFIED (LLE, `tools/sample_follow_check.py`): `+6` stays and `+7` moves, on held notes up
/// and down with no hysteresis, and on an upward glide.
pub(super) fn slot_of(above: f32) -> usize {
    // The margin keeps a computed 6.0000005 on the lower slot.
    ((above - 6.001) / 12.0).ceil().clamp(0.0, 3.0) as usize
}

/// What a sounding sample voice needs to follow its pitch. The default keeps the note-on step.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct SampleFollow {
    /// Pitch in Hz that `sample_step` stands for; `0` = the step does not move.
    pub ref_hz: f32,
    /// The key the SY kernel was picked by at note on, layer octave included; `None` without
    /// `sample_pitch_fw`, where the struck note picks it.
    ///
    /// VERIFIED (run, `docs/research/synth-sample-kernel-rule.md` section 13): the ARM stores
    /// note + Octave Shift + transpose as the voice key and the kernel follows it. A Legato note
    /// sends the SY nothing new (`sample-pitch-census.md` section 8), so the kernel stays.
    /// Checks: `the_kernel_follows_the_layer_octave_only_with_the_firmware_law`,
    /// `a_legato_note_keeps_the_kernel_of_the_first_note`.
    key: Option<u8>,
    /// Mono / Legato only.
    pub ladder: Option<Ladder>,
    pub(super) fade: Option<Fade>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Ladder {
    /// Key of the first note, layer octave included: the ladder and the pitch count from it.
    pub key: u8,
    /// Coarse tune in semitones (it picks the slot) and fine tune in cents (it does not).
    pub semis: i32,
    pub cents: f32,
    /// Velocity the zones are picked with (`SynthSampleSound::zone_for`).
    pub velocity: Option<u8>,
    /// Fast Atk as the note started: each zone is read from its own start.
    pub fast_atk: bool,
    pub slot: usize,
}

impl Ladder {
    /// The slot for a voice whose pitch is `ratio` times that of its first note.
    fn slot_at(&self, ratio: f32) -> usize {
        let moved = if ratio == 1.0 {
            0.0
        } else {
            12.0 * ratio.log2()
        };
        let above = i32::from(self.key) + self.semis - i32::from(slot_keys(self.key)[0]);
        slot_of(above as f32 + moved)
    }
}

impl SampleFollow {
    /// The state of a new voice: `target_hz` is the pitch its step is computed for, `start_hz` the
    /// pitch it sounds first (a glide starts away from the target).
    pub fn new(target_hz: f32, start_hz: f32, ladder: Option<Ladder>) -> Self {
        let ladder = ladder.map(|l| Ladder {
            slot: l.slot_at(start_hz / target_hz),
            ..l
        });
        Self {
            ref_hz: target_hz,
            key: None,
            ladder,
            fade: None,
        }
    }

    /// The same state for a voice whose SY key is `key`.
    pub fn with_key(self, key: u8) -> Self {
        Self {
            key: Some(key),
            ..self
        }
    }

    /// Whether a slot left is still ramping down.
    #[cfg(test)]
    pub fn fading(&self) -> bool {
        self.fade.is_some()
    }

    /// The key that picks the interpolation kernel of a voice struck as `note` (transpose
    /// included).
    pub fn kernel_key(&self, note: u8) -> u8 {
        self.key.unwrap_or(note)
    }

    /// The key whose zone the voice starts on.
    pub fn zone_key(&self, key: u8) -> u8 {
        self.ladder.map_or(key, |l| slot_keys(l.key)[l.slot])
    }
}

/// Moves `v` to the slot of its present pitch and returns the factor of its step: present pitch
/// over `ref_hz`, times the vibrato ratio `vib`. `1.0` when the voice does not follow. `uni_level`
/// is the layer's Unison setting now: a plan made for another one does not sound.
pub(super) fn advance(
    v: &mut SynthVoice,
    reads: &mut SlotReads,
    sound: &SynthSampleSound,
    vib: f32,
    uni_level: usize,
    rate: f32,
) -> f64 {
    let follow = v.sample_follow;
    if follow.ref_hz <= 0.0 {
        return 1.0;
    }
    let ratio = v.freq_hz / follow.ref_hz;
    reads.age += F_SY / f64::from(rate);
    if let Some(ladder) = follow.ladder {
        let slot = ladder.slot_at(ratio);
        if slot != ladder.slot {
            v.sample_follow.ladder = Some(Ladder { slot, ..ladder });
            switch_zone(
                v,
                reads,
                sound,
                ladder,
                slot,
                uni_level,
                rate,
                f64::from(ratio),
            );
        }
    }
    f64::from(ratio) * f64::from(vib)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_keys_are_those_the_arm_loads() {
        // Zone words of the LLE, per first key (`tools/sample_follow_check.py`).
        assert_eq!(slot_keys(48), [48, 60, 72, 84]);
        assert_eq!(slot_keys(72), [48, 60, 72, 84]);
        assert_eq!(slot_keys(55), [55, 67, 79, 91]);
        assert_eq!(slot_keys(36), [36, 48, 60, 84]);
        assert_eq!(slot_keys(30), [30, 42, 54, 90]);
        assert_eq!(slot_keys(96), [60, 72, 84, 96]);
        assert_eq!(slot_keys(100), [64, 76, 88, 100]);
    }

    #[test]
    fn a_slot_changes_past_six_semitones_and_stays_on_the_ladder() {
        for (above, slot) in [
            (-30.0, 0),
            (0.0, 0),
            (6.0, 0),
            (6.33, 1),
            (7.0, 1),
            (18.0, 1),
            (19.0, 2),
            (30.0, 2),
            (31.0, 3),
            (60.0, 3),
        ] {
            assert_eq!(slot_of(above), slot, "{above}");
        }
    }

    fn ladder(key: u8, semis: i32) -> Ladder {
        Ladder {
            key,
            semis,
            cents: 0.0,
            velocity: Some(100),
            fast_atk: false,
            slot: 0,
        }
    }

    #[test]
    fn a_new_voice_takes_the_slot_of_the_pitch_it_starts_on() {
        // A glide from 48 to 72 starts on the zone of 48; without it the zone of 72.
        let a = 2.0f32.powi(2);
        let glide = SampleFollow::new(100.0 * a, 100.0, Some(ladder(72, 0)));
        assert_eq!(glide.zone_key(72), 48);
        let jump = SampleFollow::new(100.0, 100.0, Some(ladder(72, 0)));
        assert_eq!(jump.zone_key(72), 72);
        // Coarse +7 counts: a note on 60 plays the zone of 72, as in the LLE.
        let tuned = SampleFollow::new(100.0, 100.0, Some(ladder(60, 7)));
        assert_eq!(tuned.zone_key(60), 72);
        assert_eq!(SampleFollow::default().zone_key(60), 60);
    }

    #[test]
    fn a_voice_without_a_reference_pitch_keeps_its_step() {
        let sound = SynthSampleSound::new_synthetic("Held", 60, &[0.0; 64], 48_000.0, None, 0);
        let mut v = SynthVoice {
            freq_hz: 880.0,
            ..SynthVoice::default()
        };
        assert_eq!(
            advance(&mut v, &mut SlotReads::default(), &sound, 1.5, 0, 48_000.0),
            1.0
        );
        v.sample_follow = SampleFollow::new(440.0, 440.0, None);
        assert_eq!(
            advance(&mut v, &mut SlotReads::default(), &sound, 1.0, 0, 48_000.0),
            2.0
        );
        assert_eq!(
            advance(&mut v, &mut SlotReads::default(), &sound, 1.5, 0, 48_000.0),
            3.0
        );
    }
}
