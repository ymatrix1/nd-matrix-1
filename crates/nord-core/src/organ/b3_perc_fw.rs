//! B3 percussion words the real ARM sends (second engine family `0xC00BF890` / `0xC00BE348`).
//!
//! Spec: `docs/specs/organ-engine.md` section 3.1.10. Research: `docs/research/organ-percussion-path.md`.
//! The real key-down of `Edt_Org_kModel = 0` with `Edt_Org_Preset_kB3PercEnable = 1` writes, besides
//! the nine drawbar items, one percussion item: a per-key weight into `DM 0x95241 + (n - 24)`, the
//! ring partial `DM 0xB3300 + fold(n - 24)` of the second harmonic voice record and
//! `DM 0xB44CB = 2 x weight`. The speed and level edits only change the coefficient block
//! `DM 0xB44B6 ..`. Nothing here is wired into the audio path (the native model keeps its
//! `ASSUMED` constants by default; `percussion_fw_env.rs` is the opt-in firmware law).
//!
//! The per-key weights themselves are not here: they are the firmware's table, read from the
//! user's OS update file by `b3_perc_weights.rs` (D128).

/// First and last key with a window word.
pub(super) const FIRST_KEY: i32 = 24;

/// Ring partial index `n - 24` folded into `0..=78` by octaves (`DM 0xB3300 +` index).
///
/// VERIFIED against `DM 0x95501` of every key 21..=108 in the CSV (21 -> 9, 103 -> 67).
/// Check: `the_ring_word_of_every_key_matches_the_capture`.
pub(super) fn perc_ring_index(key: i32) -> i32 {
    let mut i = key - FIRST_KEY;
    while i < 0 {
        i += 12;
    }
    while i > 78 {
        i -= 12;
    }
    i
}

/// Coefficient block `(DM word, IEEE bits)` after the percussion edits.
///
/// VERIFIED (run, `tools/arm_organ_perc.py`, `tests::the_blocks_are_the_words_the_arm_sends`):
/// enable on, harmonic 0; `fast` is `kB3PercSpeed`,
/// `soft` is `kB3PercLevel`. Off: `0xB44C0 = 1.0` only (the other words keep the image values).
/// `0xB44C0 = 0.7` is VERIFIED for Normal only. For Soft the ARM ends with `1.0`, in either order
/// of the Level and Enable edits (run, v1.66, `docs/research/organ-percussion-soft-dry.md`); the
/// 0.7 this block gives Soft is written over by the stage (`set_percussion_dry`) unless
/// `--legacy-b3-percussion-soft-dry` is given.
/// The roles (charge and decay affine maps, level, `0xB44EB` boost) are VERIFIED on the processor,
/// see `percussion_fw_env.rs` and `b3_bass_fw/perc_env_oracle.rs` (D465).
pub(super) fn perc_block(enabled: bool, fast: bool, soft: bool) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    for_each_perc_word(enabled, fast, soft, |word, value| out.push((word, value)));
    out
}

/// [`perc_block`] without a heap: `write` gets every word (safe on the audio path).
pub(super) fn for_each_perc_word(
    enabled: bool,
    fast: bool,
    soft: bool,
    mut write: impl FnMut(u32, u32),
) {
    if !enabled {
        write(0xB44C0, 0x3F80_0000);
        return;
    }
    let level = match (fast, soft) {
        (false, false) => 0x3EB2_3278,
        (true, false) => 0x3F01_3162,
        (false, true) => 0x3DA4_52F0,
        (true, true) => 0x3DEE_4510,
    };
    let (pole, offset) = if fast {
        (0x3F7F_FC10, 0xB866_8000)
    } else {
        (0x3F7F_FF58, 0xB7C0_0000)
    };
    for (word, value) in [
        (0xB44B6, 0x3F7F_C654),
        (0xB44BA, 0x3A69_4800),
        (0xB44B8, pole),
        (0xB44BC, offset),
        (0xB44BE, level),
        (0xB44C0, 0x3F33_3332),
        (0xB44EB, if soft { 0x3F80_0000 } else { 0 }),
    ] {
        write(word, value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(block: &[(u32, u32)], w: u32) -> f32 {
        f32::from_bits(block.iter().find(|x| x.0 == w).unwrap().1)
    }

    #[test]
    fn soft_and_fast_level_ratios_are_exact_constants() {
        let n = perc_block(true, false, false);
        let fast = perc_block(true, true, false);
        let soft = perc_block(true, false, true);
        assert!((word(&soft, 0xB44BE) / word(&n, 0xB44BE) - 0.230_537).abs() < 1e-5);
        assert!((word(&fast, 0xB44BE) / word(&n, 0xB44BE) - 1.45).abs() < 1e-5);
    }

    #[test]
    fn fast_pole_is_six_times_the_slow_step() {
        let slow = 1.0 - word(&perc_block(true, false, false), 0xB44B8);
        let fast = 1.0 - word(&perc_block(true, true, false), 0xB44B8);
        assert!((fast / slow - 6.0).abs() < 1e-3);
    }

    /// Check values of the words the ARM's percussion edits send to `0xB44B0..0xB44F0`
    /// (`tools/arm_organ_perc.py --settle 300`, OS v1.66): `(fast, soft, FNV)` over the words in
    /// address order, the dry gain `0xB44C0` left out for Soft (the ARM ends with 1.0).
    #[test]
    fn the_blocks_are_the_words_the_arm_sends() {
        for (fast, soft, want) in [
            (false, false, 0xf3a5_1bb1_f86a_f67d_u64),
            (true, false, 0xb139_ce2b_388e_7c5c),
            (false, true, 0x867b_c29d_b92c_96e1),
            (true, true, 0x6fc9_78d4_183c_cff0),
        ] {
            let mut words = perc_block(true, fast, soft);
            words.retain(|w| !(soft && w.0 == 0xB44C0));
            words.sort_unstable();
            let bytes: Vec<u8> = words
                .iter()
                .flat_map(|&(a, v)| [a.to_le_bytes(), v.to_le_bytes()])
                .flatten()
                .collect();
            assert_eq!(
                crate::firmware_setting::fnv1a64(&bytes),
                want,
                "{fast} {soft}"
            );
        }
    }

    #[test]
    fn off_block_and_folds() {
        assert_eq!(perc_block(false, true, true), vec![(0xB44C0, 0x3F80_0000)]);
        assert_eq!(perc_ring_index(21), 9);
        assert_eq!(perc_ring_index(103), 67);
    }

    /// Positions of the ARM key-down of every key, 2nd and 3rd harmonic (no values, D128).
    #[test]
    fn the_ring_word_of_every_key_matches_the_capture() {
        for (csv, shift) in [
            (
                include_str!("../../../../docs/research/data/organ-percussion-keys-compact.csv"),
                0,
            ),
            (
                include_str!("../../../../docs/research/data/organ-percussion-keys-3rd.csv"),
                7,
            ),
        ] {
            assert_eq!(
                csv.lines().next(),
                Some("note,key_weight_word,writes,ring_word_0x95501")
            );
            let mut seen = 0;
            for line in csv.lines().skip(1) {
                let f: Vec<&str> = line.split(',').collect();
                assert_eq!(f.len(), 4, "{line}");
                let key: i32 = f[0].parse().unwrap();
                let ring = u32::from_str_radix(&f[3][2..], 16).unwrap();
                assert_eq!(0xB3300 + perc_ring_index(key + shift) as u32, ring, "{key}");
                seen += 1;
            }
            assert_eq!(seen, 88);
        }
    }
}
