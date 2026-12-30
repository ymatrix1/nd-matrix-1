//! Piano Unison as the firmware plays it (opt-in `PianoLayer::firmware_unison`, D1118).
//!
//! VERIFIED: ARM runs of OS v1.66 with `Edt_Pno_kUnison` applied through the edit handler
//! (`tools/arm_piano_unison.py`, `docs/research/piano-unison.md`):
//! * the note's voices are detuned by `+d` cents, `d = 1, 2, 3` for Unison 1, 2, 3;
//! * one more voice starts, from the next root above the note's root (the same root at the top),
//!   level law and tuning of that root key, detuned by `-d` cents;
//! * the DSP pan words are `(0x5A, 0x26)` for the note's voices and `(0x26, 0x5A)` for the added
//!   one, against `(0x70, 0x70)` without Unison; class 4 (Clavinet) keeps `0x70` on both.
//!
//! The pan words land in fields 19 and 20 of the SMP voice record, the Q31 multipliers `F19` /
//! `F20` of the gain update (`smp_slew.rs`), so the gain is linear in the word and the first word
//! of a pair scales the first word of the SMP bus pair. VERIFIED: ARM runs
//! (`tools/arm_piano_unison.py`, `pan_targets`) and the SMP loop on the oracle
//! (`docs/research/piano-unison.md`), test `gains_are_the_smp_multiplier_ratios`.
//!
//! The note off starts one key-up voice, not detuned and with the `(0x70, 0x70)` pan words.
//! VERIFIED: ARM runs (`tools/arm_piano_unison.py --note-off`), test
//! `the_key_up_of_a_unison_note_is_one_undetuned_centred_voice`.
//!
//! ASSUMED: the first word of the SMP bus pair is the left output (not traced to the DAC).

use super::npno_level::{NpnoLevel, VoiceLevel, XLaw};
use super::touch_curve::TouchCurve;

/// Class byte that keeps equal pan words under Unison.
const UNPANNED_CLASS: u8 = 4;
/// Pan words (top byte) of the note's voices and, mirrored, of the added voice.
const PAN: [f32; 2] = [0x5A as f32, 0x26 as f32];
/// Pan word without Unison: the gain reference.
const PAN_OFF: f32 = 0x70 as f32;

/// Detune in cents of Unison level `1..=3`.
pub(super) fn detune_cents(level: u8) -> f32 {
    f32::from(level.min(3))
}

/// `(note voices, added voice)` channel gains relative to Unison off.
pub(super) fn pan_gains(class: u8) -> ([f32; 2], [f32; 2]) {
    if class == UNPANNED_CLASS {
        return ([1.0; 2], [1.0; 2]);
    }
    let [a, b] = [PAN[0] / PAN_OFF, PAN[1] / PAN_OFF];
    ([a, b], [b, a])
}

/// The added voice of `note`: its root key and level record.
pub(super) fn added_voice(
    model: &NpnoLevel,
    note: u8,
    velocity: u8,
    touch: TouchCurve,
    law: XLaw,
) -> Option<(u8, VoiceLevel)> {
    let root = model.unison_root(note)?;
    let voice = *model.voices_dyn(root, velocity, touch, true, law).last()?;
    Some((root, voice))
}

#[cfg(test)]
mod tests {
    use super::super::npno_level::{two_root_image, NpnoLevel};
    use super::super::{NpnoSound, PianoLayer, PianoSampleZone};
    use super::*;

    /// Manual p.26: three levels from subtle to more detuned, plus off (default detune).
    #[test]
    fn each_unison_level_detunes_more_than_the_one_below_and_off_is_centred() {
        let width = |level: u8| {
            let mut p = crate::piano::PianoLayer::new(48_000.0);
            p.string_resonance_enabled = false;
            p.unison = level;
            p.note_on(60, 110);
            // Short window: the phase between the two voices stays below a half turn.
            (0..512)
                .map(|_| {
                    let [l, r] = p.render_frame();
                    (l - r).abs()
                })
                .sum::<f32>()
        };
        let w = [width(0), width(1), width(2), width(3)];
        assert!(w[0] < 1e-3, "off is centred: {w:?}");
        assert!(w[1] > w[0] && w[2] > w[1] && w[3] > w[2], "{w:?}");
    }
    use std::sync::Arc;

    fn layer(class: u8, unison: u8, firmware: bool) -> PianoLayer {
        let mut snd = NpnoSound::new_synthetic("u", 60, &[0.2; 4096], 48_000.0);
        let stroke = snd.strokes[0].clone();
        snd.strokes = vec![stroke; 2];
        snd.strokes[1].root_key = 63;
        snd.firmware_level = NpnoLevel::parse(&two_root_image(60, 63, class)).map(Arc::new);
        let mut piano = PianoLayer::new(48_000.0);
        piano.set_sound(Some(Arc::new(snd)));
        piano.unison = unison;
        piano.firmware_unison = firmware;
        piano
    }

    #[test]
    fn unison_adds_the_next_root_detuned_down_and_mirrored() {
        let mut p = layer(1, 2, true);
        p.note_on(60, 90);
        let voices: Vec<_> = p.voices.iter().filter(|v| v.active).collect();
        // Class 1 is a two-voice class: the pair from root 60 plus one voice from root 63.
        assert_eq!(voices.len(), 3);
        let added = voices.iter().find(|v| v.stroke_idx == Some(1)).unwrap();
        let main = voices.iter().find(|v| !v.extra).unwrap();
        let cents = |step: f64, semis: f64| 1200.0 * (step / 2f64.powf(semis / 12.0)).log2();
        assert!((cents(main.sample_step, 0.0) - 2.0).abs() < 1e-3);
        assert!((cents(added.sample_step, -3.0) + 2.0).abs() < 1e-3);
        let l = 0x5A as f32 / 0x70 as f32;
        let r = 0x26 as f32 / 0x70 as f32;
        assert_eq!(main.firmware_pan, Some([l, r]));
        assert_eq!(added.firmware_pan, Some([r, l]));
    }

    #[test]
    fn gains_are_the_smp_multiplier_ratios() {
        use super::super::slew_voice::initial_record;
        let gains = |left: u32, right: u32| {
            let mut record = initial_record(0.5, 1.0);
            record.gain_l_mul = (left << 24) as i32;
            record.gain_r_mul = (right << 24) as i32;
            let g = record.step();
            [g.left as f32, g.right as f32]
        };
        let off = gains(0x70, 0x70);
        let (note, added) = pan_gains(1);
        for (words, want) in [(gains(0x5A, 0x26), note), (gains(0x26, 0x5A), added)] {
            for ch in 0..2 {
                assert!((words[ch] / off[ch] - want[ch]).abs() < 1e-6, "{ch}");
            }
        }
    }

    #[test]
    fn clavinet_class_is_not_panned_and_the_top_root_is_its_own_neighbour() {
        assert_eq!(pan_gains(4), ([1.0; 2], [1.0; 2]));
        let model = NpnoLevel::parse(&two_root_image(60, 63, 4)).unwrap();
        assert_eq!(model.unison_root(60), Some(63));
        assert_eq!(model.unison_root(63), Some(63));
        assert_eq!(model.unison_root(10), None);
    }

    /// ARM runs (`tools/arm_piano_unison.py`): the note off of a Unison note starts one key-up
    /// voice, at the note's own pitch with the pan words of Unison off.
    #[test]
    fn the_key_up_of_a_unison_note_is_one_undetuned_centred_voice() {
        let mut p = layer(1, 3, true);
        let mut sound = NpnoSound::clone(p.sound.as_ref().unwrap());
        sound.zones.push(PianoSampleZone {
            key_low: 0,
            key_high: 127,
            vel_low: 1,
            vel_high: 127,
            root_key: 60,
            stroke_idx: 0,
            tune_cents: 0,
            trigger_release: true,
            damper_down: false,
        });
        p.set_sound(Some(Arc::new(sound)));
        p.note_on(60, 90);
        p.note_off(60);
        let ups: Vec<_> = p
            .voices
            .iter()
            .filter(|v| v.active && v.is_release_sample)
            .collect();
        assert_eq!(ups.len(), 1);
        assert_eq!(ups[0].firmware_pan, None);
        assert_eq!(ups[0].sample_step, 1.0);
        // The render must not run a detuned copy of the key-up either.
        let start = ups[0].sample_pos_detune;
        for _ in 0..64 {
            p.render_frame();
        }
        let up = p.voices.iter().find(|v| v.is_release_sample).unwrap();
        assert_eq!(
            up.sample_pos_detune, start,
            "no detuned double in the render"
        );
    }

    #[test]
    fn without_the_flag_or_without_unison_voices_are_unchanged() {
        for (unison, firmware) in [(2, false), (0, true)] {
            let mut p = layer(1, unison, firmware);
            p.note_on(60, 90);
            assert!(p
                .voices
                .iter()
                .filter(|v| v.active)
                .all(|v| { v.firmware_pan.is_none() && v.stroke_idx == Some(0) }));
        }
    }
}
