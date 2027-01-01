//! The words of a held Farfisa key: every weight falls as more keys are held, and the shared bias
//! rises with them (`docs/research/organ-farfisa-key-count.md`).

/// One key's weight word with one key held, the unit of [`key_weight`].
#[cfg(test)]
pub(in crate::organ) const ONE_KEY: u32 = 0x3CAA_AA80;

/// The weight of each held key with `held` keys down (at least 1), as the ARM writes it:
/// `floor(2^23 / (48 + 8 (held - 1))) * 2^-23`.
///
/// VERIFIED: bit for bit on every sum of every held key, pressed and released, for 1 to 63 keys
/// held in `24..=89`, each of two layers counting its own keys, `tools/arm_farfisa_keys.py`
/// (v1.66; velocity does not enter). ASSUMED: from 64 keys, and for the ninth-tab sum when a key
/// above 89 goes down with many keys held near the top, where the ARM does not rewrite it
/// (`docs/research/organ-farfisa-key-count.md`).
pub(in crate::organ) fn key_weight(held: u32) -> f32 {
    let divisor = 48 + 8 * held.max(1).saturating_sub(1);
    ((1u32 << 23) / divisor) as f32 / (1u32 << 23) as f32
}

/// The shared bias words with `held` keys down, from the word `one` of one key: `one` times the
/// sum of the held weights over the weight of one key.
///
/// VERIFIED: within 1.2e-4 of the ARM words for the same keys, exact for 1,
/// `tools/arm_farfisa_keys.py`.
pub(in crate::organ) fn bias(one: f32, held: u32) -> f32 {
    one * (held as f32 * key_weight(held) / key_weight(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_weight_falls_with_the_held_keys() {
        for (held, word) in [
            (1, ONE_KEY),
            (2, 0x3C92_4900),
            (3, 0x3C80_0000),
            (4, 0x3C63_8E00),
            (12, 0x3BF0_F000),
            (20, 0x3BA3_D700),
        ] {
            assert_eq!(key_weight(held).to_bits(), word, "{held} keys");
        }
    }

    #[test]
    fn the_bias_is_the_one_key_word_at_one_key_and_grows() {
        let one = -0.009_602_9f32;
        assert_eq!(bias(one, 1).to_bits(), one.to_bits());
        assert!((bias(one, 2) / one - 96.0 / 56.0).abs() < 1e-4);
        assert!((bias(one, 5) / one - 3.0).abs() < 1e-4);
    }
}
