//! The synth voice buses of a tone chip's strip (D1317, `docs/research/sample-deemphasis.md`).
//!
//! A tone pass writes 4 samples per voice bus at twice the frame rate, and two tone passes run per
//! FX pass of 4 frames. Copying the newest pass alone plays 4 of every 8 samples in a block, which
//! puts images at `10,850.6 Hz +- f` (-30 dB) on every synth, sample and FM voice.
//!
//! * EMPIRICAL (run): the 8 samples of consecutive passes are one continuous 86.8 kHz stream with
//!   nothing above -90 dB past 7 kHz.
//! * ASSUMED: the 2:1 step takes every second sample. The hardware's filter is not identified; with
//!   no energy near 21.7 kHz in the stream the choice does not move the audible band.

/// Words of the three layer buses in each FX core's 40 word half: `+0x00`, `+0x08`, `+0x10`
/// (`lle-fx-routing.md` section 8). The other words are copied from the newest pass unchanged.
const VOICE_WORDS: usize = 24;
/// Words of one bus per pass: 4 samples, left and right.
const BUS_WORDS: usize = 8;

/// Wire words of the voice buses at the start of a transmit half (both FX cores).
pub fn words() -> usize {
    2 * VOICE_WORDS
}

/// Whether a voice bus word differs between two reads of a transmit half.
pub fn changed(was: &[u32], now: &[u32]) -> bool {
    was.iter()
        .zip(now)
        .take(2 * VOICE_WORDS)
        .any(|(a, b)| a != b)
}

/// The words FX receives: those of `newest` (a transmit half in wire order, memory words
/// `0, 40, 1, 41, ...`), with samples 0 and 2 of each of the two `passes` `[older, newer]` on the
/// voice buses. Replaces the content of `out`.
pub fn halve_rate(newest: &[u32], passes: &[Vec<u32>; 2], out: &mut Vec<u32>) {
    out.clear();
    out.extend_from_slice(newest);
    for (k, word) in out.iter_mut().enumerate() {
        let (core, mem) = (k % 2, k / 2);
        if mem >= VOICE_WORDS {
            continue;
        }
        let (bus, at) = (mem / BUS_WORDS * BUS_WORDS, mem % BUS_WORDS);
        let (frame, side) = (at / 2, at % 2);
        let source = 2 * (bus + 4 * (frame % 2) + side) + core;
        if let Some(&v) = passes[frame / 2].get(source) {
            *word = v;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Memory word `m` of core `c` holds `1000 pass + 100 c + m`.
    fn pass(n: u32) -> Vec<u32> {
        (0..80u32)
            .map(|k| 1000 * n + 100 * (k % 2) + k / 2)
            .collect()
    }

    #[test]
    fn the_voice_words_of_both_cores_lead_the_half() {
        assert_eq!(words(), 48);
    }

    #[test]
    fn a_voice_bus_takes_every_second_sample_of_both_passes() {
        let mut out = Vec::new();
        halve_rate(&pass(2), &[pass(1), pass(2)], &mut out);
        // core 0, bus 0: samples 0 and 2 of pass 1, then of pass 2, both sides
        let bus: Vec<u32> = (0..8).map(|m| out[2 * m]).collect();
        assert_eq!(bus, [1000, 1001, 1004, 1005, 2000, 2001, 2004, 2005]);
        // core 1, bus 2 (memory words 16..24)
        assert_eq!(out[2 * 16 + 1], 1116);
        assert_eq!(out[2 * 23 + 1], 2121);
    }

    #[test]
    fn the_other_words_stay_those_of_the_newest_half() {
        let mut out = vec![7; 200];
        halve_rate(&pass(3), &[pass(1), pass(2)], &mut out);
        assert_eq!(out[2 * VOICE_WORDS..], pass(3)[2 * VOICE_WORDS..]);
        assert_eq!(out.len(), 80);
    }

    #[test]
    fn only_a_voice_word_marks_the_voice_half() {
        let mut other = pass(1);
        other[2 * VOICE_WORDS] += 1;
        assert!(!changed(&pass(1), &other));
        other[2 * VOICE_WORDS - 1] += 1;
        assert!(changed(&pass(1), &other));
    }
}
