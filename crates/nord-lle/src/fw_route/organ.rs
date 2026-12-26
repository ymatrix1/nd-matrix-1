//! The organ lane of PNO core 2's strip (`docs/research/organ-dry-gap-by-model.md`).
//!
//! A tone pass writes its organ words into one half of the transmit ring and the next pass into
//! the other, two passes per FX pass. A pass holds 2 stereo samples (`L, R, L, R`) at the frame
//! rate and FX core 1 reads 2 stereo samples per FX pass, so the copy takes the first sample of
//! each pass, as the voice buses take every second sample ([`super::voice`]).
//!
//! * EMPIRICAL (run): word 0 of the four reaches only the left output and word 1 only the right
//!   one (one word zeroed at a time in a temporary build, `lle_engine_run`, `B3 Shade`).
//! * EMPIRICAL (run): the samples of consecutive passes are one continuous stream at the frame
//!   rate. With the rotary on, left and right differ.
//! * ASSUMED: that the 2:1 step takes every second sample, unfiltered, and that the hardware
//!   delivers both passes. The timing of the two cores is not modelled. Unfiltered, the step
//!   folds organ content above a quarter of the frame rate (10.85 kHz) back below it.

/// Memory words of the organ lane in each column of a transmit half.
const FIRST: usize = 24;
const WORDS: usize = 4;

/// Wire index of memory word `m` of column `col` (a half in wire order is `0, 40, 1, 41, ...`).
fn at(m: usize, col: usize) -> usize {
    2 * m + col
}

/// Wire indices of the organ words of a transmit half (both columns).
pub fn wire_range() -> std::ops::Range<usize> {
    at(FIRST, 0)..at(FIRST + WORDS, 0)
}

/// Whether an organ word differs between two reads of a transmit half.
pub fn changed(was: &[u32], now: &[u32]) -> bool {
    wire_range().any(|k| was.get(k) != now.get(k))
}

/// Writes the organ words FX receives into `out`: the first stereo sample (words 0 and 1) of the
/// `older` pass, then of the `newer` one. A half too short to hold the lane leaves `out` alone.
pub fn both_passes(out: &mut [u32], older: &[u32], newer: &[u32]) {
    let end = at(FIRST + WORDS, 0);
    if [out.len(), older.len(), newer.len()]
        .iter()
        .any(|&n| n < end)
    {
        return;
    }
    for col in 0..2 {
        for (k, (half, m)) in [(older, 0), (older, 1), (newer, 0), (newer, 1)]
            .into_iter()
            .enumerate()
        {
            out[at(FIRST + k, col)] = half[at(FIRST + m, col)];
        }
    }
}

/// The firmware rate copy: both stereo samples of one pass, as that pass holds them (D1520).
pub fn one_pass(out: &mut [u32], half: &[u32]) {
    let lane = at(FIRST, 0)..at(FIRST + WORDS, 0);
    if let (Some(out), Some(half)) = (out.get_mut(lane.clone()), half.get(lane)) {
        out.copy_from_slice(half);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pass with the stereo samples `(a, a + 1)` and `(b, b + 1)` in column 0.
    fn pass(a: u32, b: u32) -> Vec<u32> {
        let mut half = vec![0u32; 80];
        for (k, v) in [a, a + 1, b, b + 1].into_iter().enumerate() {
            half[at(FIRST + k, 0)] = v;
        }
        half
    }

    #[test]
    fn the_first_stereo_sample_of_each_pass_keeps_left_and_right() {
        let (older, newer) = (pass(10, 20), pass(30, 40));
        let mut out = newer.clone();
        both_passes(&mut out, &older, &newer);
        let lane: Vec<u32> = (0..4).map(|k| out[at(FIRST + k, 0)]).collect();
        assert_eq!(lane, [10, 11, 30, 31]);
    }

    #[test]
    fn one_pass_keeps_both_stereo_samples_and_ignores_a_short_half() {
        let mut out = pass(1, 2);
        one_pass(&mut out, &pass(30, 40));
        assert_eq!(out, pass(30, 40));
        one_pass(&mut out, &[7; 4]);
        assert_eq!(out, pass(30, 40));
    }

    #[test]
    fn the_other_words_are_left_as_they_were() {
        let mut out: Vec<u32> = (0..80).collect();
        both_passes(&mut out, &pass(1, 2), &pass(3, 4));
        for (k, &v) in out.iter().enumerate() {
            if !(at(FIRST, 0)..at(FIRST + WORDS, 0)).contains(&k) {
                assert_eq!(v, k as u32);
            }
        }
        let mut short = vec![7u32; 8];
        both_passes(&mut short, &pass(1, 2), &pass(3, 4));
        assert_eq!(short, [7; 8]);
    }

    #[test]
    fn only_an_organ_word_marks_the_organ_half() {
        let mut other = pass(1, 2);
        other[0] = 9;
        assert!(!changed(&pass(1, 2), &other));
        assert!(changed(&pass(1, 2), &pass(1, 3)));
    }
}
