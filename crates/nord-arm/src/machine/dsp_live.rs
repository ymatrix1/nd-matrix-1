//! Opt-in live layer of the DSP to ARM return path: words the ARM reads that only the DSP writes.
//!
//! [`DspReturn`](super::dsp_return::DspReturn) answers a read from the SY voice masks, then from
//! the shadow of the words the ARM itself sent. A word the DSP computes on its own is in neither
//! and reads 0 (or, on the multi-word routines, is not answered). With this layer on, each such
//! word is remembered as *wanted*; the engine copies it from the running core after every tick
//! (`nord_lle::live_return`) and later reads answer it.
//!
//! The ARM's own writes always win: a word it sent is never taken from the core, which may not have
//! processed the message yet. The cost is that a word the ARM wrote once and the DSP then changed
//! stays at what the ARM wrote. A wanted word reads 0 the first time (the value arrives after the
//! tick), and a poll loop inside one tick sees no change.

use std::collections::HashMap;

/// ASSUMED: most distinct words remembered. The reads known today are under 20 words
/// (`docs/research/dsp-to-arm-return.md` s2); later ones past the cap are counted, not served.
pub const WANTED_CAP: usize = 256;

/// `(chip, core, DM word)`, as the keys of the shadow.
pub type Word = (u32, u32, u32);

/// The wanted words and the values the engine has fetched for them.
#[derive(Clone, Debug, Default)]
pub struct LiveWords {
    wanted: Vec<Word>,
    values: HashMap<Word, u32>,
    /// Wants refused by [`WANTED_CAP`].
    pub refused: u64,
}

impl LiveWords {
    /// Remember `word`. Allocates for a new word (the layer is for the offline engine).
    pub fn want(&mut self, word: Word) {
        if self.wanted.contains(&word) {
        } else if self.wanted.len() < WANTED_CAP {
            self.wanted.push(word);
        } else {
            self.refused += 1;
        }
    }

    /// The words to fetch, in the order the ARM first read them.
    pub fn wanted(&self) -> &[Word] {
        &self.wanted
    }

    /// Store the value the engine read from the core.
    pub fn set(&mut self, word: Word, value: u32) {
        self.values.insert(word, value);
    }

    /// The fetched value, `None` before the first fetch.
    pub fn get(&self, word: &Word) -> Option<u32> {
        self.values.get(word).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_wanted_once_and_has_a_value_only_after_a_fetch() {
        let mut l = LiveWords::default();
        l.want((1, 1, 0xB_0168));
        l.want((1, 1, 0xB_0168));
        assert_eq!(l.wanted(), [(1, 1, 0xB_0168)]);
        assert_eq!(l.get(&(1, 1, 0xB_0168)), None);
        l.set((1, 1, 0xB_0168), 7);
        assert_eq!(l.get(&(1, 1, 0xB_0168)), Some(7));
    }

    #[test]
    fn words_past_the_cap_are_counted_and_not_kept() {
        let mut l = LiveWords::default();
        for k in 0..WANTED_CAP as u32 + 3 {
            l.want((0, 1, k));
        }
        assert_eq!((l.wanted().len(), l.refused), (WANTED_CAP, 3));
    }
}
