//! The list pointer words of a `kRvbType` block as the firmware sends them.
//!
//! The committed type words (`docs/research/data/fx-type-words.csv`) were captured while
//! `[obj + 0x38]` of the reverb record was 0: the term the ARM adds to 18 of those words
//! saturated, which left them as `0xC000_xxxx` / `0x3FFF_xxxx` words that step outside the delay
//! line. `fw_rvbm_words::RING_WORDS` holds the words with the field installed.

use super::fw_ext40::Fp;
use super::fw_rvbm::ReverbMulti;
use super::fw_rvbm_words as words;

impl<F: Fp> ReverbMulti<F> {
    /// Runs the tap lists with the pointer words the firmware sends, in place of the captured
    /// ones. The delay line and the filter state are kept. It changes the level and the tail a lot.
    ///
    /// VERIFIED for the words (full boot, types 2, 7, 10) and word for word against the oracle
    /// run on them (`tests_fw_rvbm_ring.rs`). ASSUMED for the sound of the hardware: no hardware
    /// tail clip was compared.
    ///
    /// Check: `the_port_with_the_firmware_words_reproduces_the_oracle`.
    pub fn set_ring_words(&mut self, on: bool) {
        if self.ring_words == on {
            return;
        }
        self.before_change();
        self.ring_words = on;
        let Some(k) = words::TYPES.iter().position(|&t| t == self.rvb_type) else {
            return;
        };
        if !on {
            for &(a, w) in &words::TYPE_WORDS[k] {
                if words::RING_WORDS[k][0].iter().any(|&(b, _)| b == a) {
                    self.core.wr(a, w);
                }
            }
        }
        self.write_color(k, self.color);
    }

    /// Writes the firmware's pointer words of type `k` and the current colour when the switch is on.
    pub(super) fn apply_ring_words(&mut self, k: usize) {
        if self.ring_words {
            for &(a, w) in &words::RING_WORDS[k][self.color] {
                self.core.wr(a, w);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::fw_rvbm::FwReverbMultiF32;
    use super::*;

    /// A word of the saturated capture: the flag of `0xC000_xxxx` / `0x3FFF_xxxx` and neighbours.
    fn flagged(w: u32) -> bool {
        matches!(w >> 16, 0xBFFF | 0xC000 | 0x3FFF | 0x4000)
    }

    fn pointers(r: &FwReverbMultiF32) -> Vec<u32> {
        words::RING_WORDS[0][0]
            .iter()
            .map(|&(a, _)| r.word(a))
            .collect()
    }

    #[test]
    fn the_firmware_table_has_no_flagged_word_and_the_captured_one_does() {
        for per_type in &words::RING_WORDS {
            for &(_, w) in per_type.iter().flatten() {
                assert!(!flagged(w), "{w:#010x}");
            }
        }
        let plain = FwReverbMultiF32::new(11).unwrap();
        assert!(pointers(&plain).into_iter().any(flagged));
    }

    #[test]
    fn the_switch_and_a_colour_change_keep_the_pointer_words_and_off_restores_them() {
        let plain = FwReverbMultiF32::new(11).unwrap();
        let mut r = plain.clone();
        r.set_ring_words(true);
        assert!(!pointers(&r).into_iter().any(flagged));
        r.set_color(2);
        r.set_type(9);
        assert!(!pointers(&r).into_iter().any(flagged));
        r.set_type(11);
        r.set_color(0);
        r.set_ring_words(false);
        assert_eq!(pointers(&r), pointers(&plain));
    }
}
