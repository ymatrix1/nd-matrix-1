//! The words of the oracle B3 chord (`60 64 67`, drawbars `888000000`) that come from the
//! firmware's key taper and percussion tables: windows 1 and 2, `G` and the percussion carrier.
//! `b3-fw-chord-delta.csv` holds the other captured words only (D128).
//!
//! VERIFIED: the 13 words equal the former captured ones bit for bit (`CHORD_FNV`).
//! Check: `the_chord_words_equal_the_capture`.

use super::b3_bass_fw::Machine;
use super::b3_fw_key_tables::KeyTables;
use super::b3_fw_keys::B3Keys;

/// The rest of the chord's key-down words, as captured.
pub(super) const CHORD_DELTA: &str =
    include_str!("../../../../docs/research/data/b3-fw-chord-delta.csv");

const W1: u32 = 0x9_51F1;
const W2: u32 = 0x9_5241;
/// The gain word `G`.
const G: u32 = 0xB_44C9;
/// Twice the sum of window 2 (the percussion carrier).
const CARRIER: u32 = 0xB_44CB;

/// `(DM word, IEEE bits)` of the chord, in address order.
fn chord_words(tables: &KeyTables) -> Vec<(u32, u32)> {
    let mut keys = B3Keys::new(tables);
    keys.set_drawbars(&[8, 8, 8, 0, 0, 0, 0, 0, 0]);
    for key in [60, 64, 67] {
        keys.key_down(key);
    }
    let (w1, w2) = keys.windows();
    let mut out = Vec::new();
    for (base, window) in [(W1, &w1[..]), (W2, &w2[..])] {
        for (k, w) in window.iter().enumerate() {
            if *w != 0.0 {
                out.push((base + k as u32, w.to_bits()));
            }
        }
    }
    out.push((G, keys.g().to_bits()));
    out.push((CARRIER, (2.0 * w2.iter().sum::<f32>()).to_bits()));
    out
}

/// Loads the chord's key-down words over the B3 install state of `m`.
pub(super) fn load_chord(m: &mut Machine, tables: &KeyTables) {
    m.load_image(CHORD_DELTA);
    for (address, bits) in chord_words(tables) {
        m.wr(address, bits);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::organ::b3_bass_fw::real_image;

    /// Check value of the 13 captured words (`address`, `bits`, little endian).
    const CHORD_FNV: u64 = 0x81e5_f27e_f1fd_1e72;

    fn fnv1a64(words: &[(u32, u32)]) -> u64 {
        words
            .iter()
            .flat_map(|(a, v)| [a.to_le_bytes(), v.to_le_bytes()])
            .flatten()
            .fold(0xcbf2_9ce4_8422_2325, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
            })
    }

    #[test]
    fn the_delta_file_holds_no_table_words() {
        for line in CHORD_DELTA.lines().filter(|l| l.starts_with("M,")) {
            let f: Vec<&str> = line.split(',').collect();
            let base = u32::from_str_radix(f[1], 16).unwrap();
            for a in base..base + f[2].split(' ').count() as u32 {
                let table = (W1..W2 + 80).contains(&a) || a == G || a == CARRIER;
                assert!(!table, "{a:x} is computed, not stored");
            }
        }
    }

    /// Needs the OS update file.
    #[test]
    fn the_chord_words_equal_the_capture() {
        let Some(image) = real_image() else { return };
        let words = chord_words(&image.keys);
        assert_eq!(words.len(), 13);
        assert_eq!(fnv1a64(&words), CHORD_FNV);
    }

    #[test]
    fn made_up_tables_give_both_windows_the_gain_and_the_carrier() {
        let words = chord_words(&KeyTables::synthetic());
        assert!(words.iter().any(|w| (W1..W2).contains(&w.0)));
        assert!(words.iter().any(|w| (W2..W2 + 80).contains(&w.0)));
        assert_eq!(words.last().unwrap().0, CARRIER);
    }
}
