//! Level and stroke record of the key-up (release) sample, as the firmware computes them at
//! note-off.
//!
//! VERIFIED (D1107): ARM runs of OS v1.66 (`tools/arm_piano_keyup.py --scenario plain --velocity v`),
//! the `F15` words of note 60 on five factory sounds at velocities 100, 105, 110, 116, 117 and 127
//! (`key_up_words_by_velocity_equal_the_arm`); routine `0xC00A1E00` (level) and the selector
//! `0xC00A22B0`. `docs/research/piano-release-level.md`.
//!
//! 1. `p` is stored per voice at note-on: `max(selection position, record byte 0x05)`. The key-up
//!    reads it from the note's first voice, the extra one when the class starts two
//!    ([`NpnoLevel::key_up_start`]). D1107 had it as the main stroke's byte `0x33`, which is the
//!    damper-down voice's selection position and so agrees only for that voice (D1373).
//! 2. The key-up record is the layer-2 record with the largest threshold (byte `0x74`) at or below
//!    `q = p`; while `p` is above its byte `0x05`, `q += 5` (up to 249) and it is picked again.
//! 3. `F15 = level_q23(max(0, rec[0x5E] + 2 X - 2 b))`, `X = 5`, `b` the signed per-key byte at
//!    file offset `0x2B8`.
//!
//! The strike velocity is the only velocity input: note-off velocities 1 and 127 give the same words.

use super::super::level_q23::{level_q23, level_table};
use super::super::touch_curve::TouchCurve;
use super::super::velocity_curve::x_from_position_dyn;
use super::{NpnoLevel, Stroke, XLaw, EXTRA_VOICE_BIAS, POSITION_MAX, TWO_VOICE_CLASSES};

/// `X` of the note-off level call per dB of the note's attenuation: `X = -5 * m`, `m` the meter
/// byte of the note's voice that the ARM reads back from the SMP at note-off (dB, -96..=-1).
///
/// VERIFIED: ARM listing `0xC003A93C..0xC003AA5C` and lookup `0xC00B6B34` (read channel
/// `0xC0066E64`, SMP `DM 0x92772`); the words of ARM runs with the reply answered
/// (`tools/arm_piano_keyup.py --meter-db`) are checked by
/// `tests::key_up_words_at_faded_meter_readings_equal_the_arm`
/// (`docs/research/piano-keyup-release-swell.md`).
const KEY_UP_X_PER_DB: i32 = 5;
/// Position step of the selector's retry loop (VERIFIED: listing `0xC00A2664`).
/// Checked by `tests::the_retry_step_is_the_add_of_the_arm_selector`.
const RETRY_STEP: u16 = 5;
/// Stroke layer of the key-up samples (`NPNO_STROKE_RELEASE`).
const KEY_UP_LAYER: u8 = 2;

impl NpnoLevel {
    /// `(record, F15 in Q23)` of the key-up sample for the note struck at `velocity`; `None` when
    /// the note is unmapped or its root has no key-up stroke.
    /// `soft`: Soft Release on, so `b` comes from `0x5CE` when the file has that data.
    /// `string_res`: String Res as the note was struck; it picks the extra voice's stroke.
    pub fn key_up(
        &self,
        note: u8,
        velocity: u8,
        touch: TouchCurve,
        soft: bool,
        string_res: bool,
    ) -> Option<(u16, u32)> {
        self.key_up_dyn(note, velocity, touch, soft, string_res, 0)
    }

    /// [`Self::key_up`] for a note whose voice reads `attenuation_db` below full scale, under an [`XLaw`] (the value `voices_dyn` takes): Dyn Comp `0..=3`, and
    /// with the harpsichord shift on, a harpsichord's own key-up selector.
    ///
    /// VERIFIED: the key-up attenuation word is `max(0, 5 - (X_dc - X_off) / 2)`, the difference
    /// truncated toward zero, `X` the word of the strike position (listing
    /// `0xC00AA63C..0xC00AA6CC`), checked against ARM note-off runs
    /// (`key_up_under_dyn_comp_equals_the_arm`).
    pub(crate) fn key_up_dyn(
        &self,
        note: u8,
        velocity: u8,
        touch: TouchCurve,
        soft: bool,
        string_res: bool,
        law: impl Into<XLaw>,
    ) -> Option<(u16, u32)> {
        let law: XLaw = law.into();
        let meter_x = KEY_UP_X_PER_DB * i32::from(law.meter_db.clamp(1, 96));
        let dyn_comp = law.dyn_comp;
        let velocity = velocity.clamp(1, 127);
        let harpsichord = law.harpsichord_shift && self.is_harpsichord();
        let record = self.key_up_record(
            note,
            velocity,
            touch,
            string_res,
            dyn_comp,
            harpsichord,
            meter_x,
        )?;
        let table = if soft && self.has_soft_release() {
            &self.facts.key_up_soft
        } else {
            &self.key_up_bytes
        };
        let b = i32::from(table[usize::from(note.min(127))]);
        let strike = touch.velocity_position(velocity);
        let raised = x_from_position_dyn(strike, dyn_comp) - x_from_position_dyn(strike, 0);
        let x = (meter_x - i32::from(raised) / 2).max(0);
        let n = i32::from(record.offset) + 2 * x - 2 * b;
        Some((record.index, level_q23(level_table(), n)))
    }
}

impl NpnoLevel {
    /// The key-up stroke record of a note struck at `velocity`, with `meter_x` the `X` of the
    /// note's meter.
    ///
    /// VERIFIED: listing `0xC00A2544..0xC00A257C` (offset `min(X - below - A, 249) - byte 0x5A`,
    /// applied when not negative) with `A = X(t) - t` stored at note-on (`0xC00AA6B8..D4`), and
    /// `tests::key_up_words_at_faded_meter_readings_equal_the_arm`. Library version 5 adds the
    /// key term to `p` itself; that is not modelled (ASSUMED no factory file needs it).
    #[allow(clippy::too_many_arguments)]
    fn key_up_record(
        &self,
        note: u8,
        velocity: u8,
        touch: TouchCurve,
        string_res: bool,
        dyn_comp: u8,
        harpsichord: bool,
        meter_x: i32,
    ) -> Option<&Stroke> {
        if harpsichord {
            return self.pick(
                note,
                KEY_UP_LAYER,
                harpsichord_position(meter_x, self.key_sum(note)),
            );
        }
        let strike = touch.velocity_position(velocity);
        let t = u16::from(strike);
        let limit = self.key_up_start(note, t, string_res)?;
        // The faded note raises the position: `X` against the key term, the velocity word kept
        // at note-on and byte `0x33` of the record at the start position.
        let first = self.pick(note, KEY_UP_LAYER, limit)?;
        let kept = i32::from(x_from_position_dyn(strike, dyn_comp)) - i32::from(strike);
        let below = (60 - i32::from(self.key_sum(note))) / 2;
        let raise =
            (meter_x - below - kept).min(i32::from(POSITION_MAX)).max(0) - i32::from(first.floor);
        let mut position = limit + u16::try_from(raise.max(0)).unwrap_or(0);
        position = position.min(POSITION_MAX);
        let mut record: &Stroke = self.pick(note, KEY_UP_LAYER, position)?;
        while limit > u16::from(record.limit) && position + RETRY_STEP <= POSITION_MAX {
            position += RETRY_STEP;
            record = self.pick(note, KEY_UP_LAYER, position)?;
        }
        Some(record)
    }

    /// The position `p` of the key-up selector for a note struck at velocity position `t`.
    ///
    /// VERIFIED: listing `0xC00A2130..0xC00A218C` (the stored value) and ARM runs from a fresh
    /// boot per note (`tools/arm_piano_keyup_select.py`, D1373). The two voices tie in the
    /// selector's score, and the first one built wins from a fresh boot; with older voices in the
    /// slots the main voice can win instead, which is not modelled (ASSUMED). Library versions 2
    /// and 3 store the position alone; no factory file is one, and that is not modelled either.
    fn key_up_start(&self, note: u8, t: u16, string_res: bool) -> Option<u16> {
        let main = self.pick(note, 0, t)?;
        let (voice, position) = if !TWO_VOICE_CLASSES.contains(&self.class) {
            (main, t)
        } else if string_res && self.has_layer(note, 1) {
            let position = u16::from(main.floor);
            (self.pick(note, 1, position)?, position)
        } else {
            let position = (t + EXTRA_VOICE_BIAS).min(POSITION_MAX);
            (self.pick(note, 0, position)?, position)
        };
        Some(position.max(u16::from(voice.limit)))
    }
}

/// Key-up selector position of a harpsichord: `X - (60 - b1 - b2 - b3) / 2` (the division
/// toward zero) held in `0..=249`. It does not depend on the strike.
///
/// VERIFIED: the selector takes its own branch when `P[0x44] != 0` (ARM `0xC00A2330..0xC00A2350`,
/// OS v1.66), with no retry loop; position and record of 21 note-off runs on the three factory
/// harpsichords (`harpsichord_key_up_words_equal_the_arm`,
/// `docs/research/piano-harpsichord.md`).
fn harpsichord_position(x: i32, key_sum: i16) -> u16 {
    let below = (60 - i32::from(key_sum)) / 2;
    (x - below).clamp(0, i32::from(POSITION_MAX)) as u16
}

#[cfg(test)]
mod tests {
    use super::super::{test_image, NpnoLevel, B_KEY_UP, RECORDS, RECORD_LEN};
    use super::*;
    use crate::cbin::Ns4BackupArchive;

    /// Main records `(offset, threshold, floor)` then key-up records `(offset, threshold, limit)`.
    fn model(main: &[(u8, u8)], key_up: &[(i16, u8, u8)], b: i8) -> NpnoLevel {
        let mut strokes: Vec<(u8, i16, u8)> = main.iter().map(|&(t, _)| (0, 0, t)).collect();
        strokes.extend(key_up.iter().map(|&(off, t, _)| (KEY_UP_LAYER, off, t)));
        let mut image = test_image(60, &strokes, 0);
        for (i, &(_, floor)) in main.iter().enumerate() {
            image[RECORDS + RECORD_LEN * i + 0x33] = floor;
        }
        for (i, &(_, _, limit)) in key_up.iter().enumerate() {
            image[RECORDS + RECORD_LEN * (main.len() + i) + 0x05] = limit;
        }
        image[B_KEY_UP + 60] = b as u8;
        NpnoLevel::parse(&image).unwrap()
    }

    #[test]
    fn a_record_whose_limit_is_below_the_note_position_is_skipped() {
        // Position 14 (velocity 110): record 0 (threshold 7) has limit 13, so 14, 19, 24.
        let m = model(&[(0, 0), (7, 14)], &[(-31, 7, 13), (-41, 22, 31)], -14);
        assert_eq!(
            m.key_up(60, 110, TouchCurve::Medium, false, true)
                .unwrap()
                .0,
            3
        );
        // Velocity 127: position 0, record 0 is within its limit; n = -31 + 10 + 28 = 7.
        let (record, q) = m.key_up(60, 127, TouchCurve::Medium, false, true).unwrap();
        assert_eq!((record, q), (2, level_q23(level_table(), 7)));
    }

    #[test]
    fn the_first_voice_of_a_two_voice_class_sets_the_start_position() {
        // Main records, then one damper-down record (layer 1) with byte 0x05 = 9.
        let mut image = test_image(60, &[(0, 0, 0), (0, 0, 50), (1, 0, 0)], 0);
        image[RECORDS + 0x33] = 70;
        image[RECORDS + RECORD_LEN + 0x05] = 65;
        image[RECORDS + RECORD_LEN * 2 + 0x05] = 9;
        image[super::super::CLASS_BYTE] = 5;
        let m = NpnoLevel::parse(&image).unwrap();
        // Velocity 127 is position 0.
        assert_eq!(
            m.key_up_start(60, 0, true),
            Some(70),
            "damper voice at main 0x33"
        );
        image[RECORDS + 0x33] = 0;
        let low = NpnoLevel::parse(&image).unwrap();
        assert_eq!(
            low.key_up_start(60, 0, true),
            Some(9),
            "record byte 0x05 wins"
        );
        // Without the damper stroke the second normal stroke sits at T + 20.
        assert_eq!(m.key_up_start(60, 0, false), Some(20));
        assert_eq!(
            m.key_up_start(60, 40, false),
            Some(65),
            "record byte 0x05 wins"
        );
        image[super::super::CLASS_BYTE] = 4;
        let single = NpnoLevel::parse(&image).unwrap();
        assert_eq!(single.key_up_start(60, 14, true), Some(14), "one voice: T");
    }

    #[test]
    fn no_key_up_stroke_means_no_level() {
        let m = model(&[(0, 0)], &[], 0);
        assert!(m.key_up(60, 100, TouchCurve::Medium, false, true).is_none());
        assert!(m.key_up(10, 100, TouchCurve::Medium, false, true).is_none());
    }

    /// The factory bank in `.reference/` or `NS4_FACTORY_BACKUP`, when present (D20).
    #[track_caller]
    fn factory_bank() -> Option<(Ns4BackupArchive, std::fs::File)> {
        let path = std::env::var_os("NS4_FACTORY_BACKUP")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../.reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b")
            });
        if !path.is_file() {
            nord_testskip::skip("factory bank not found (.reference/ or NS4_FACTORY_BACKUP)");
            return None;
        }
        let archive = Ns4BackupArchive::open(&path).unwrap();
        let file = std::fs::File::open(&path).unwrap();
        Some((archive, file))
    }

    /// VERIFIED: key-up words of ARM note-off runs on note 60 under Dyn Comp Off, 1, 2 and 3
    /// (8 velocities each), Black Upright and Velvet Grand (v1.66, reproduced 2026-12-26 with
    /// `tools/arm_piano_dyn_comp_levels.py --velocities 1,20,40,64,90,100,115,127`). Black Upright
    /// velocity 90 sits on a boundary: after the lower strikes, Dyn Comp Off read 7,826,848 (the
    /// velocity 89 word), and struck alone or in three other orders it reads 7,053,950, the value
    /// here. Dyn Comp 3 once read 7,648,083 the same way.
    #[test]
    fn key_up_under_dyn_comp_equals_the_arm() {
        let Some((archive, mut file)) = factory_bank() else {
            return;
        };
        const VELOCITIES: [u8; 8] = [1, 20, 40, 64, 90, 100, 115, 127];
        let cases: [(&str, [[u32; 4]; 8]); 2] = [
            (
                "Piano/Upright/Black Upright Med 6.1.npno",
                [
                    [8_388_607, 7_218_829, 5_345_895, 4_051_430], // velocity 1
                    [8_388_607, 7_736_949, 6_284_355, 5_104_483], // velocity 20
                    [8_388_607, 8_292_257, 7_218_829, 6_140_820], // velocity 40
                    [8_388_607, 8_388_607, 8_292_257, 7_560_237], // velocity 64
                    [7_053_950, 7_053_950, 6_892_838, 6_892_838], // velocity 90
                    [7_053_950, 7_053_950, 7_218_829, 7_218_829], // velocity 100
                    [6_284_355, 6_581_568, 6_892_838, 7_053_950], // velocity 115
                    [5_729_588, 6_000_564, 6_431_245, 6_431_245], // velocity 127
                ],
            ),
            (
                "Piano/Grand/Velvet Grand Med 6.1.npno",
                [
                    [8_388_607, 8_388_607, 7_736_949, 5_863_511], // velocity 1
                    [8_388_607, 8_388_607, 8_388_607, 7_387_561], // velocity 20
                    [8_388_607, 8_388_607, 8_388_607, 8_388_607], // velocity 40
                    [8_388_607, 8_388_607, 8_388_607, 8_388_607], // velocity 64
                    [8_388_607, 8_388_607, 8_388_607, 8_388_607], // velocity 90
                    [8_388_607, 8_388_607, 8_388_607, 8_388_607], // velocity 100
                    [8_388_607, 8_388_607, 8_388_607, 8_388_607], // velocity 115
                    [7_736_949, 8_102_861, 8_388_607, 8_388_607], // velocity 127
                ],
            ),
        ];
        for (name, words) in cases {
            let bytes = archive.read_entry(&mut file, name).unwrap();
            let m = NpnoLevel::parse(&bytes).unwrap();
            for (velocity, row) in VELOCITIES.into_iter().zip(words) {
                for (dc, want) in (0u8..).zip(row) {
                    let (_, got) = m
                        .key_up_dyn(60, velocity, TouchCurve::Medium, false, true, dc)
                        .unwrap();
                    assert!(
                        got.abs_diff(want) <= 2,
                        "{name} velocity {velocity} dyn comp {dc}: {got} != {want}"
                    );
                }
            }
        }
    }

    #[test]
    fn harpsichord_position_is_the_key_up_x_less_half_of_sixty_minus_the_key_sum() {
        assert_eq!(harpsichord_position(5, -55), 0);
        assert_eq!(harpsichord_position(5, 60), 5);
        assert_eq!(harpsichord_position(5, 61), 5);
        assert_eq!(harpsichord_position(5, 80), 15);
    }

    /// VERIFIED: record and level word of ARM note-off runs on the three factory harpsichords,
    /// `(key, velocity, record, F15)`. The level is not shifted by the harpsichord `X >> 2`
    /// (`X = 5`), and the record does not follow the velocity. Returns early without the bank.
    #[test]
    fn harpsichord_key_up_words_equal_the_arm() {
        let Some((archive, mut file)) = factory_bank() else {
            return;
        };
        const AT: [(u8, u8); 7] = [
            (36, 100),
            (48, 30),
            (60, 1),
            (60, 127),
            (67, 64),
            (72, 100),
            (84, 90),
        ];
        const A: u32 = 5_863_511;
        const B: u32 = 6_581_568;
        let cases: [(&str, [(u16, u32); 7]); 3] = [
            (
                "French Harpsi 1D",
                [
                    (19, A),
                    (35, A),
                    (56, A),
                    (56, A),
                    (69, A),
                    (73, A),
                    (92, A),
                ],
            ),
            (
                "Ital Harpsich 1B Long",
                [
                    (7, B),
                    (21, B),
                    (33, B),
                    (33, B),
                    (39, B),
                    (45, B),
                    (57, 6_284_355),
                ],
            ),
            (
                "Ital Harpsich 1D Lute",
                [(7, B), (19, B), (31, B), (31, B), (37, B), (43, B), (55, B)],
            ),
        ];
        for (name, words) in cases {
            let path = format!("Piano/Clavinet/{name}  6.1.npno");
            let bytes = archive.read_entry(&mut file, &path).unwrap();
            let m = NpnoLevel::parse(&bytes).unwrap();
            for ((key, velocity), (record, word)) in AT.into_iter().zip(words) {
                let law = XLaw {
                    harpsichord_shift: true,
                    ..XLaw::default()
                };
                let (got_record, got) = m
                    .key_up_dyn(key, velocity, TouchCurve::Medium, false, true, law)
                    .unwrap();
                assert!(
                    got_record == record && got.abs_diff(word) <= 4,
                    "{name} {key} {velocity}: ({got_record}, {got}) != ({record}, {word})"
                );
            }
        }
    }

    /// Key-up records and words of the D1107 runs (two sounds with a damper-down voice).
    #[test]
    fn factory_sounds_reproduce_the_arm_key_up_words() {
        let Some((archive, mut file)) = factory_bank() else {
            return;
        };
        type Words = &'static [(u8, u32)];
        let cases: [(&str, Words); 2] = [
            (
                "Piano/Grand/Velvet Grand Med 6.1.npno",
                &[
                    (100, 0x3F7F_FFFE),
                    (116, 0x3F7F_FFFE),
                    (117, 0x3F6C_1CEA),
                    (127, 0x3F6C_1CEA),
                ],
            ),
            (
                "Piano/Upright/Black Upright Med 6.1.npno",
                &[
                    (1, 0x3F7F_FFFE),
                    (100, 0x3F57_44FC),
                    (105, 0x3F3F_C886),
                    (116, 0x3F2E_DA68),
                ],
            ),
        ];
        for (name, words) in cases {
            let bytes = archive.read_entry(&mut file, name).unwrap();
            let m = NpnoLevel::parse(&bytes).unwrap();
            for &(velocity, word) in words {
                let (_, q) = m
                    .key_up(60, velocity, TouchCurve::Medium, false, true)
                    .unwrap();
                assert_eq!(
                    (q as f32 / 8_388_608.0).to_bits(),
                    word,
                    "{name} {velocity}"
                );
            }
        }
    }

    /// ARM `F15` words (Q23) at note 60, velocity 90, String Res on (the default program), D1293.
    /// Returns early without the factory bank (D20).
    #[test]
    fn factory_sounds_reproduce_the_arm_soft_release_words() {
        let Some((archive, mut file)) = factory_bank() else {
            return;
        };
        let mut load =
            |name: &str| NpnoLevel::parse(&archive.read_entry(&mut file, name).unwrap()).unwrap();
        const FULL: u32 = 8_388_607;

        let velvet = load("Piano/Grand/Velvet Grand Med 6.1.npno");
        for (velocity, off, soft) in [
            (40, FULL, 5_470_849),
            (90, FULL, 3_824_041),
            (127, 7_736_949, 3_070_410),
        ] {
            let word = |soft| {
                let touch = TouchCurve::Medium;
                velvet.key_up(60, velocity, touch, soft, true).unwrap().1
            };
            assert_eq!((word(false), word(true)), (off, soft), "{velocity}");
        }
        assert!(velvet.dyn_comp_eligible() && velvet.has_soft_release());

        // `(file, soft word, has data)`.
        for (name, soft, data) in [
            (
                "Piano/Electric/EP1 Deep Timbre Lrg 6.1.npno",
                1_703_416,
                true,
            ),
            ("Piano/Electric/Wurlitzer 1  6.3.npno", 4_873_972, true),
            ("Piano/Grand/Bright Grand Sml 6.1.npno", FULL, false),
        ] {
            let m = load(name);
            assert_eq!(m.has_soft_release(), data, "{name}");
            let word = |soft| m.key_up(60, 90, TouchCurve::Medium, soft, true).unwrap().1;
            assert_eq!((word(false), word(true)), (FULL, soft), "{name}");
        }
        assert!(load("Piano/Clavinet/French Harpsi 1D  6.1.npno").is_harpsichord());
    }

    /// Key-up record and `F15` of note 60 from fresh-boot ARM runs
    /// (`tools/arm_piano_keyup_select.py`, D1373): `(velocity, String Res, record, word)`.
    #[test]
    fn factory_sounds_reproduce_the_arm_key_up_records() {
        let Some((archive, mut file)) = factory_bank() else {
            return;
        };
        const FULL: u32 = 8_388_607;
        type Runs = &'static [(u8, bool, u16, u32)];
        let cases: [(&str, Runs); 5] = [
            (
                "Piano/Electric/EP1 Deep Timbre Lrg 6.1.npno",
                &[(90, true, 144, FULL), (127, true, 142, 0x67_f7e3)],
            ),
            (
                "Piano/Grand/Bright Grand Sml 6.1.npno",
                &[(90, true, 207, FULL), (127, true, 205, 0x6c_e2a9)],
            ),
            (
                "Piano/Grand/Velvet Grand Med 6.1.npno",
                &[
                    (90, true, 364, FULL),
                    (90, false, 365, FULL),
                    (127, true, 362, 0x76_0e75),
                    (127, false, 363, FULL),
                ],
            ),
            (
                "Piano/Upright/Black Upright Med 6.1.npno",
                &[(90, true, 232, 0x6b_a27e), (90, false, 235, FULL)],
            ),
            (
                "Piano/Electric/Wurlitzer 1  6.3.npno",
                &[(90, true, 130, FULL), (127, true, 127, FULL)],
            ),
        ];
        for (name, runs) in cases {
            let m = NpnoLevel::parse(&archive.read_entry(&mut file, name).unwrap()).unwrap();
            for &(velocity, string_res, record, word) in runs {
                let touch = TouchCurve::Medium;
                let got = m.key_up(60, velocity, touch, false, string_res);
                assert_eq!(got, Some((record, word)), "{name} {velocity} {string_res}");
            }
        }
    }

    #[test]
    fn the_key_up_opt_in_plays_the_record_the_firmware_picks_at_its_own_level() {
        let sfz = "<group> lokey=c4 hikey=b4 pitch_keycenter=60
<region> sample=n.wav
<region> sample=r.wav trigger=release
";
        let wav = crate::piano::tests::build_test_wav_i16(48_000, 261.63, 4096);
        let mut sound =
            crate::piano::NpnoSound::from_sfz_str("Key Up", sfz, |_| Ok(wav.clone())).unwrap();
        // Records 0 (main), 1 (unused) and 2 (key-up): the sound needs three strokes.
        let stroke = sound.strokes[0].clone();
        sound.strokes = vec![stroke; 3];
        let mut image = test_image(60, &[(0, 0, 0), (0, 0, 120), (KEY_UP_LAYER, -5, 0)], 0);
        image[RECORDS + RECORD_LEN * 2 + 0x05] = 255;
        sound.firmware_level = NpnoLevel::parse(&image).map(std::sync::Arc::new);
        let sound = std::sync::Arc::new(sound);
        let mut piano = crate::piano::PianoLayer::new(48_000.0);
        piano.set_sound(Some(sound));
        piano.firmware_key_up = true;
        piano.note_on(60, 20);
        piano.note_off(60);
        let key_up = piano.voices.iter().find(|v| v.is_release_sample).unwrap();
        // n = -5 + 10 - 0 = 5, independent of the soft note.
        let want = level_q23(level_table(), 5) as f32 / 8_388_608.0;
        assert_eq!(key_up.stroke_idx, Some(2));
        assert!((key_up.amp - want).abs() < 1e-5, "{} {want}", key_up.amp);
    }

    #[test]
    fn string_res_changed_while_held_does_not_move_the_key_up_record() {
        let sfz = "<group> lokey=c4 hikey=b4 pitch_keycenter=60
<region> sample=n.wav
<region> sample=r.wav trigger=release
";
        let wav = crate::piano::tests::build_test_wav_i16(48_000, 261.63, 4096);
        let mut sound =
            crate::piano::NpnoSound::from_sfz_str("Held", sfz, |_| Ok(wav.clone())).unwrap();
        let stroke = sound.strokes[0].clone();
        sound.strokes = vec![stroke; 4];
        // Main, damper-down, then key-up records from positions 0 and 15.
        let records = [
            (0, 0, 0),
            (1, 0, 0),
            (KEY_UP_LAYER, -5, 0),
            (KEY_UP_LAYER, -5, 15),
        ];
        let mut image = test_image(60, &records, 0);
        image[super::super::CLASS_BYTE] = 5;
        for key_up in [2, 3] {
            image[RECORDS + RECORD_LEN * key_up + 0x05] = 255;
        }
        sound.firmware_level = NpnoLevel::parse(&image).map(std::sync::Arc::new);
        let sound = std::sync::Arc::new(sound);
        // Struck with String Res on (damper voice, position 0) or off (position T + 20).
        for (struck, record) in [(true, 2), (false, 3)] {
            let mut piano = crate::piano::PianoLayer::new(48_000.0);
            piano.set_sound(Some(sound.clone()));
            piano.firmware_key_up = true;
            piano.firmware_string_res = true;
            piano.string_resonance_enabled = struck;
            piano.note_on(60, 127);
            piano.string_resonance_enabled = !struck;
            piano.note_off(60);
            let key_up = piano.voices.iter().find(|v| v.is_release_sample).unwrap();
            assert_eq!(key_up.stroke_idx, Some(record), "struck {struck}");
        }
    }

    /// VERIFIED: `(note, velocity, record offset, F15)` of the key-up after a strike under a half
    /// pedal, Soft Release on, Velvet Grand, each from a fresh boot (`piano-half-pedal.md` s2).
    /// Returns early without the factory backup (D20).
    #[test]
    fn half_pedal_key_ups_equal_the_arm() {
        let path = std::env::var_os("NS4_FACTORY_BACKUP")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../.reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b")
            });
        if !path.is_file() {
            nord_testskip::skip("factory bank not found (.reference/ or NS4_FACTORY_BACKUP)");
            return;
        }
        let archive = Ns4BackupArchive::open(&path).unwrap();
        let mut file = std::fs::File::open(&path).unwrap();
        let bytes = archive
            .read_entry(&mut file, "Piano/Grand/Velvet Grand Med 6.1.npno")
            .unwrap();
        let model = NpnoLevel::parse(&bytes).unwrap();
        for (note, velocity, word) in [
            (60, 90, 0.517_632f32),
            (60, 110, 0.455_861),
            (60, 127, 0.410_845),
            (36, 64, 0.567_752),
            (36, 90, 0.450_625),
        ] {
            let (_, q23) = model
                .key_up(note, velocity, TouchCurve::Medium, true, false)
                .unwrap();
            let got = q23 as f32 / 8_388_608.0;
            assert!((got - word).abs() < 1e-6, "{note} {velocity}: {got} {word}");
        }
    }

    /// `add r1, r1, #5` at `0xC00A2664`. Skips without the v1.66 update file.
    #[test]
    fn the_retry_step_is_the_add_of_the_arm_selector() {
        use crate::dsp_image::test_matrix::{arm_word, with_v166_code};
        with_v166_code(|code| {
            assert_eq!(
                arm_word(code, 0xC00A_2664),
                0xE281_1000 | u32::from(RETRY_STEP)
            );
        });
    }

    /// `add r1, r1, #5` and `cmp r1, #0xF9` of the retry loop. Returns early without the v1.66
    /// update file.
    #[test]
    fn retry_step_and_limit_equal_the_image() {
        let Some(code) = crate::fw_image_v166::code() else {
            return;
        };
        assert_eq!(code.immediate(0xC00A_2664), u32::from(RETRY_STEP));
        assert_eq!(code.immediate(0xC00A_2670), u32::from(POSITION_MAX));
    }

    /// `F15` (Q23) the ARM writes at note-off of note 60 at velocities 100, 105, 110, 116, 117 and
    /// 127, each from a fresh boot (`tools/arm_piano_keyup.py --scenario plain`). Returns early
    /// without the factory bank (D20).
    #[test]
    fn key_up_words_by_velocity_equal_the_arm() {
        let Some((archive, mut file)) = factory_bank() else {
            return;
        };
        const FULL: u32 = 8_388_607;
        const VELOCITIES: [u8; 6] = [100, 105, 110, 116, 117, 127];
        for (name, words) in [
            (
                "Grand/Velvet Grand Med 6.1",
                [FULL, FULL, FULL, FULL, 7_736_949, 7_736_949],
            ),
            (
                "Grand/Astoria Grand Lrg 6.1",
                [FULL, FULL, 7_826_848, 7_826_848, 7_826_848, 7_826_848],
            ),
            (
                "Upright/Black Upright Med 6.1",
                [
                    7_053_950, 6_284_355, 6_284_355, 5_729_588, 5_729_588, 5_729_588,
                ],
            ),
            ("Electric/Wurlitzer 1  6.3", [FULL; 6]),
            ("Upright/Felt Upright Lrg 6.2", [FULL; 6]),
        ] {
            let member = format!("Piano/{name}.npno");
            let m = NpnoLevel::parse(&archive.read_entry(&mut file, &member).unwrap()).unwrap();
            for (velocity, want) in VELOCITIES.into_iter().zip(words) {
                let (_, got) = m
                    .key_up(60, velocity, TouchCurve::Medium, false, true)
                    .unwrap();
                assert_eq!(got, want, "{name} {velocity}");
            }
        }
    }

    /// The `X` term of the level law on one record: each further dB takes about 1 dB off, and the
    /// reading is held to 1..=96.
    #[test]
    fn the_key_up_level_follows_the_meter_as_the_arm_does() {
        let image = test_image(60, &[(0, 0, 0), (KEY_UP_LAYER, 10, 0)], 0);
        let m = NpnoLevel::parse(&image).expect("level model");
        let word = |db| {
            let law = XLaw {
                meter_db: db,
                ..XLaw::default()
            };
            m.key_up_dyn(60, 90, TouchCurve::Medium, false, false, law)
                .expect("key-up record")
                .1
        };
        assert_eq!(word(0), word(1), "the meter is read as at least 1 dB down");
        assert_eq!(word(200), word(96), "and at most 96");
        for db in [10u8, 20, 40, 60] {
            let want = level_q23(level_table(), 10 + 10 * i32::from(db));
            assert_eq!(word(db), want, "{db} dB");
            let drop = 20.0 * (word(db) as f32 / word(1) as f32).log10();
            let dry = -f32::from(db - 1);
            assert!(
                (drop - dry).abs() < 0.1 * f32::from(db),
                "{db} dB gave {drop}"
            );
        }
    }

    /// VERIFIED: the key-up level words of the ARM with the note-off meter read answered
    /// (`tools/arm_piano_keyup.py --meter-db`, OS v1.66, note-off, default program): the record
    /// and the level both move with the meter. Returns early without the factory backup (D20).
    #[test]
    fn key_up_words_at_faded_meter_readings_equal_the_arm() {
        let path = std::env::var_os("NS4_FACTORY_BACKUP")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../.reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b")
            });
        if !path.is_file() {
            nord_testskip::skip("factory bank not found (.reference/ or NS4_FACTORY_BACKUP)");
            return;
        }
        let archive = Ns4BackupArchive::open(&path).unwrap();
        let mut file = std::fs::File::open(&path).unwrap();
        let velvet = "Piano/Grand/Velvet Grand Med 6.1.npno";
        let upright = "Piano/Upright/Black Upright Med 6.1.npno";
        // `(sound, note, velocity, F15 at 1, 20, 30, 40 and 60 dB)`.
        let cases: [(&str, u8, u8, [f32; 5]); 5] = [
            (
                velvet,
                60,
                90,
                [
                    0.999_999_9,
                    0.127_921_7,
                    0.051_355_6,
                    0.018_156_887,
                    0.001_801_371_6,
                ],
            ),
            (
                velvet,
                60,
                20,
                [
                    0.999_999_9,
                    0.183_010_7,
                    0.057_644_725,
                    0.018_156_887,
                    0.001_801_371_6,
                ],
            ),
            (
                velvet,
                60,
                127,
                [
                    0.922_316_2,
                    0.115_289_45,
                    0.051_355_6,
                    0.018_156_887,
                    0.001_801_371_6,
                ],
            ),
            (
                velvet,
                48,
                90,
                [
                    0.999_999_9,
                    0.127_921_7,
                    0.050_182_58,
                    0.017_742_157,
                    0.001_760_244_4,
                ],
            ),
            (
                upright,
                60,
                90,
                [
                    0.840_896_37,
                    0.102_711_2,
                    0.039_829_97,
                    0.012_545_586,
                    0.001_244_664_2,
                ],
            ),
        ];
        let mut wrong = Vec::new();
        for (name, note, velocity, words) in cases {
            let model = NpnoLevel::parse(&archive.read_entry(&mut file, name).unwrap()).unwrap();
            for (meter_db, want) in [1u8, 20, 30, 40, 60].into_iter().zip(words) {
                let law = XLaw {
                    meter_db,
                    ..XLaw::default()
                };
                let (_, q23) = model
                    .key_up_dyn(note, velocity, TouchCurve::Medium, false, true, law)
                    .expect("key-up record");
                let got = q23 as f32 / 8_388_608.0;
                if (got - want).abs() > 2e-6 {
                    wrong.push(format!(
                        "{note} v{velocity} {meter_db} dB: {got} ARM {want}"
                    ));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
