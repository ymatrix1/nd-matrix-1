//! Hold-decay rate words of a stroke: one per semitone, stored in the stroke record.
//!
//! VERIFIED (D1383):
//! * record bytes `0x36..0x6E` hold 14 big-endian words. The loader copies them into a packed
//!   24-bit table (`0xC00AB230..0xC00AB28C`) and the note-on reads entry
//!   `min(root + 1 - note, 13)` as the rate word (`0xC00A90A0`): entry 0 is one semitone above
//!   the stroke root, entry 1 the root, entry 13 twelve below;
//! * the word is `F17` in Q23 (`F17 = word / 2^23`). No pitch ratio is computed at note-on: the
//!   read is indexed by whole semitones, so tuning cents have no way in;
//! * entry 1 equals `2^23 + s`, `s` the `i16` at byte `0x3C`, on all 14,461 factory normal and
//!   damper strokes; the other entries are within 1 of `-s * 2^((1 - k) / 12)` rounded, not
//!   always equal to it;
//! * check: `tools/arm_smp_slew_init.py rates`, `tests::factory_words_match_the_arm_runs` and,
//!   for the two laws over all strokes, `tests::every_factory_stroke_follows_the_word_law`.
//!
//! The clamp at entry 13 is read from the listing; no factory note that far below its root
//! sounds (ASSUMED reachable only by a transposed keyboard).

/// First byte of the table in a stroke record. VERIFIED: the loader `0xC00AB230..0xC00AB28C`
/// copies the words from here; checked by `tests::factory_words_match_the_arm_runs`.
const TABLE: usize = 0x36;
/// Entries of the table. VERIFIED: the loader's loop count (`cmp r5, #0xE`) and the reader's
/// clamp at 13 (`0xC00A90D4`), listing of OS v1.66.
/// Checked by `tests::the_entry_count_is_the_clamp_of_the_arm_reader`.
pub(super) const ENTRIES: usize = 14;

/// The table of one stroke record (at least `0x6E` bytes).
pub(super) fn parse(record: &[u8]) -> [u32; ENTRIES] {
    std::array::from_fn(|k| {
        let at = TABLE + 4 * k;
        u32::from_be_bytes([record[at], record[at + 1], record[at + 2], record[at + 3]])
    })
}

/// Record byte of the word a waiting String Res strike decays by (`resonance_voices/lift.rs`),
/// just before the table. VERIFIED: the ARM packs it in front of the table and reads it for the
/// voice record (`0xC00A8650..0xC00A866C`), checked by
/// `tests::the_resonance_word_is_half_the_decay_before_the_table` and on the factory words by
/// `piano::resonance_voices::tests::velvet_grand_levels_equal_the_arm`.
const RESONANCE_WORD: usize = 0x2E;

/// That word as a String Res voice carries it: its decay halved, `w + (2^23 - w) / 2` (the ARM
/// does this for voice kind 2). `0` for a record without the word.
pub(super) fn resonance_word(record: &[u8]) -> u32 {
    let at = RESONANCE_WORD;
    let w = u32::from_be_bytes([record[at], record[at + 1], record[at + 2], record[at + 3]]);
    if w == 0 {
        return 0;
    }
    w + 0x80_0000u32.saturating_sub(w) / 2
}

/// The rate word of `note` on a stroke with root key `root`. A note more than one semitone above
/// the root (no factory keymap has one) takes entry 0 (ASSUMED).
pub(super) fn word(table: &[u32; ENTRIES], root: u8, note: u8) -> u32 {
    let k = (i16::from(root) + 1 - i16::from(note)).clamp(0, ENTRIES as i16 - 1);
    table[k as usize]
}

#[cfg(test)]
mod tests {
    use super::super::NpnoLevel;
    use super::*;

    #[test]
    fn entries_are_big_endian_words_from_byte_0x36() {
        let mut record = [0u8; 0x76];
        for k in 0..ENTRIES {
            record[TABLE + 4 * k..TABLE + 4 * k + 4]
                .copy_from_slice(&(0x007F_FF00 + k as u32).to_be_bytes());
        }
        let table = parse(&record);
        assert_eq!((table[0], table[13]), (0x007F_FF00, 0x007F_FF0D));
    }

    #[test]
    fn the_resonance_word_is_half_the_decay_before_the_table() {
        let mut record = [0u8; 0x76];
        assert_eq!(resonance_word(&record), 0);
        // Decays 185, 210, 233, 267 are carried as 93, 105, 117, 134.
        for (decay, half) in [(185, 93), (210, 105), (233, 117), (267, 134)] {
            record[RESONANCE_WORD..RESONANCE_WORD + 4]
                .copy_from_slice(&(0x80_0000u32 - decay).to_be_bytes());
            assert_eq!(resonance_word(&record), 0x80_0000 - half, "{decay}");
        }
    }

    #[test]
    fn the_index_counts_down_from_one_above_the_root() {
        let table: [u32; ENTRIES] = std::array::from_fn(|k| k as u32);
        for (note, want) in [(61, 0), (60, 1), (59, 2), (48, 13), (40, 13), (63, 0)] {
            assert_eq!(word(&table, 60, note), want, "note {note}");
        }
    }

    /// Always runs: the word of the picked record and of the played note reaches the voice.
    #[test]
    fn the_voice_carries_the_entry_of_its_record_and_note() {
        use super::super::{test_image, RECORDS, RECORD_LEN};
        // Note 60 on root 62 (entry 3); two layer-0 records split at velocity position 50.
        let mut image = test_image(62, &[(0, 0, 0), (0, 0, 50)], 0);
        for record in 0..2 {
            for k in 0..ENTRIES {
                let at = RECORDS + RECORD_LEN * record + TABLE + 4 * k;
                let word = 0x007F_0000 + (record as u32) * 0x100 + k as u32;
                image[at..at + 4].copy_from_slice(&word.to_be_bytes());
            }
        }
        let m = NpnoLevel::parse(&image).unwrap();
        for (velocity, want) in [(127, 0x007F_0003), (1, 0x007F_0103)] {
            let voice = *m.voices(60, velocity).last().unwrap();
            assert_eq!(voice.rate_word, want, "velocity {velocity}");
        }
    }

    /// ARM rate words as `d` of `1 - d / 2^24` at velocity 100. Returns early without the factory
    /// bank (D20).
    #[test]
    fn factory_words_match_the_arm_runs() {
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
        let archive = crate::cbin::Ns4BackupArchive::open(&path).unwrap();
        let mut file = std::fs::File::open(&path).unwrap();
        type Runs = &'static [(u8, u32)];
        let cases: [(&str, Runs); 2] = [
            (
                "Piano/Upright/Felt Upright Lrg 6.2.npno",
                &[(57, 318), (58, 336), (61, 294)],
            ),
            (
                "Piano/Grand/Velvet Grand Med 6.1.npno",
                &[(57, 190), (58, 178), (61, 202)],
            ),
        ];
        for (name, runs) in cases {
            let m = NpnoLevel::parse(&archive.read_entry(&mut file, name).unwrap()).unwrap();
            for &(note, d) in runs {
                let main = *m.voices(note, 100).last().unwrap();
                assert_eq!(2 * (0x80_0000 - main.rate_word), d, "{name} {note}");
            }
        }
    }

    /// The word law over every normal and damper stroke of the factory bank: entry 1 is
    /// `2^23 + s` (`s` the `i16` at byte `0x3C`), the others are within 1 of the rounded
    /// semitone scaling of `s`. Returns early without the bank (D20).
    #[test]
    fn every_factory_stroke_follows_the_word_law() {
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
        let archive = crate::cbin::Ns4BackupArchive::open(&path).unwrap();
        let mut file = std::fs::File::open(&path).unwrap();
        let mut strokes = 0;
        for (idx, entry) in archive.entries().iter().enumerate() {
            if !entry.name.ends_with(".npno") {
                continue;
            }
            // count at 0x64C, records of 118 bytes from 0x75E
            let head = archive
                .read_entry_prefix_by_index(&mut file, idx, 0x64E)
                .unwrap();
            let count = usize::from(u16::from_be_bytes([head[0x64C], head[0x64D]]));
            let image = archive
                .read_entry_prefix_by_index(&mut file, idx, 0x75E + 118 * count)
                .unwrap();
            for record in image[0x75E..].as_chunks::<118>().0 {
                if record[4] & 3 > 1 {
                    continue;
                }
                strokes += 1;
                let table = parse(record);
                let s = i16::from_be_bytes([record[0x3C], record[0x3D]]);
                let base = 0x80_0000_i64;
                assert_eq!(i64::from(table[1]), base + i64::from(s), "{}", entry.name);
                for (k, &word) in table.iter().enumerate() {
                    let scaled = -f64::from(s) * 2f64.powf((1.0 - k as f64) / 12.0);
                    let off = base - i64::from(word) - scaled.round() as i64;
                    assert!(off.abs() <= 1, "{} entry {k}: {off}", entry.name);
                }
            }
        }
        assert_eq!(strokes, 14_461);
    }

    /// The reader `0xC00A90D4` clamps the index to 13. Skips without the v1.66 update file.
    #[test]
    fn the_entry_count_is_the_clamp_of_the_arm_reader() {
        use crate::dsp_image::test_matrix::{arm_word, with_v166_code};
        with_v166_code(|code| {
            let last = ENTRIES as u32 - 1;
            assert_eq!(arm_word(code, 0xC00A_90D4), 0xE351_0000 | last);
            assert_eq!(arm_word(code, 0xC00A_90D8), 0xA3A0_1000 | last);
        });
    }

    /// The loader reads bytes `(r5 + 0xC) * 4 + 6` of the record (`0xC00AB244`, `0xC00AB24C`)
    /// for `r5` up to 14 (`0xC00AB284`); the reader clamps at 13 (`0xC00A90D4`). Returns early
    /// without the v1.66 update file.
    #[test]
    fn table_offset_and_length_equal_the_image() {
        let Some(code) = crate::fw_image_v166::code() else {
            return;
        };
        let first = code.immediate(0xC00A_B244) * 4 + (code.instruction(0xC00A_B24C) & 0xFFF);
        assert_eq!(first as usize, TABLE);
        assert_eq!(code.immediate(0xC00A_B284) as usize, ENTRIES);
        assert_eq!(code.immediate(0xC00A_90D4) as usize, ENTRIES - 1);
    }
}
