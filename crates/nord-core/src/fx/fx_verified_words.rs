//! Reads `docs/research/data/fx-verified-words.csv`: words captured from the firmware
//! (`tools/fx_verified_words.py`) that the unit tests of the FX modules compare their constants
//! with.

const CSV: &str = include_str!("../../../../docs/research/data/fx-verified-words.csv");

/// The value text of row `name`.
pub(in crate::fx) fn text(name: &str) -> &'static str {
    CSV.lines()
        .find_map(|l| {
            let mut c = l.split(',');
            (c.next() == Some(name)).then(|| c.nth(1)).flatten()
        })
        .unwrap_or_else(|| panic!("no row {name}"))
        .trim()
}

/// A `0x` word.
pub(in crate::fx) fn word(name: &str) -> u32 {
    let t = text(name).trim_start_matches("0x");
    u32::from_str_radix(t, 16).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// A decimal value.
pub(in crate::fx) fn value(name: &str) -> f32 {
    text(name).parse().unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// FNV-1a 64 of `bytes`, as the CSV writes it.
pub(in crate::fx) fn fnv(bytes: impl IntoIterator<Item = u8>) -> String {
    let h = bytes.into_iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    });
    format!("0x{h:016X}")
}

/// An integer, decimal or `0x`.
pub(in crate::fx) fn int(name: &str) -> u64 {
    let t = text(name);
    match t.strip_prefix("0x") {
        Some(h) => u64::from_str_radix(h, 16),
        None => t.parse(),
    }
    .unwrap_or_else(|e| panic!("{name}: {e}"))
}

#[test]
fn the_leslie_word_addresses_are_the_captured_ones() {
    use super::super::fw_leslie_core::{DRIVE_WORDS, MIC_WORDS};
    for (k, a) in DRIVE_WORDS.iter().enumerate() {
        assert_eq!(*a, word(&format!("leslie_drive_{k}")));
    }
    for (k, a) in MIC_WORDS.iter().enumerate() {
        assert_eq!(*a, word(&format!("leslie_mic_{k}")));
    }
}

#[test]
fn the_leslie_ring_words_are_the_image_words() {
    use super::super::fw_leslie_ring::{RINGS, RING_LEN, SECOND, SECOND_LEN};
    for (k, (at, base)) in RINGS.into_iter().enumerate() {
        assert_eq!(at, word(&format!("leslie_ring_base_{k}_at")));
        assert_eq!(base, word(&format!("leslie_ring_base_{k}")));
    }
    for (k, (at, base)) in SECOND.into_iter().enumerate() {
        assert_eq!(at, word(&format!("leslie_second_base_{k}_at")));
        assert_eq!(base, word(&format!("leslie_second_base_{k}")));
    }
    assert_eq!(RING_LEN, word("leslie_ring_len_0"));
    assert_eq!(SECOND_LEN, word("leslie_second_len_0"));
}

#[test]
fn the_drive_tables_hash_like_the_image_words() {
    // Needs the OS update file (`NS4_WAVE_TABLES`, D1371): the tables are not in the repository.
    let Some(t) = super::super::drive_image::real_tables() else {
        return;
    };
    for (name, table) in [("a", &t.a[..]), ("b", &t.b[..]), ("c", &t.c[..])] {
        let bytes = table.iter().flat_map(|v| v.to_bits().to_le_bytes());
        assert_eq!(
            fnv(bytes),
            text(&format!("drive_table_{name}_fnv")),
            "{name}"
        );
    }
}
