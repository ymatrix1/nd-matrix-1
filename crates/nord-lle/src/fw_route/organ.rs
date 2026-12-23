//! The organ lane of PNO core 2's strip (D1316a, `docs/research/organ-dry-gap-by-model.md`).
//!
//! A tone pass writes its organ words into one half of the transmit ring and the next pass into
//! the other, two passes per FX pass of 4 frames. Each pass holds 2 samples, each written twice.
//! FX core 1 reads the 4 words as 4 frames (`lle-core-alias.md`, `lle-amp-stage.md` addendum 4),
//! so copying the newest half alone plays 2 of every 4 samples twice: a `cos^2` treble droop and
//! images at `10,850.6 Hz +- f` (-37 dB at 262 Hz, -14 dB at 4 kHz).
//!
//! * EMPIRICAL (run): the samples of consecutive passes are one continuous stream at the frame
//!   rate, with no image above -100 dB.
//! * ASSUMED: that the hardware delivers both passes. The timing of the two cores is not modelled.

/// Memory words of the organ lane in each column of a transmit half.
const FIRST: usize = 24;
const WORDS: usize = 4;

/// Wire index of memory word `m` of column `col` (a half in wire order is `0, 40, 1, 41, ...`).
fn at(m: usize, col: usize) -> usize {
    2 * m + col
}

/// Whether an organ word differs between two reads of a transmit half.
pub fn changed(was: &[u32], now: &[u32]) -> bool {
    (at(FIRST, 0)..at(FIRST + WORDS, 0)).any(|k| was.get(k) != now.get(k))
}

/// Writes the organ words FX receives into `out`: samples 0 and 2 of the `older` pass, then of
/// the `newer` one. A half too short to hold the lane leaves `out` alone.
pub fn both_passes(out: &mut [u32], older: &[u32], newer: &[u32]) {
    let end = at(FIRST + WORDS, 0);
    if [out.len(), older.len(), newer.len()]
        .iter()
        .any(|&n| n < end)
    {
        return;
    }
    for col in 0..2 {
        for (k, (half, m)) in [(older, 0), (older, 2), (newer, 0), (newer, 2)]
            .into_iter()
            .enumerate()
        {
            out[at(FIRST + k, col)] = half[at(FIRST + m, col)];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Organ samples `a` and `b` of one pass, each written twice, in column 0.
    fn pass(a: u32, b: u32) -> Vec<u32> {
        let mut half = vec![0u32; 80];
        for (k, v) in [a, a, b, b].into_iter().enumerate() {
            half[at(FIRST + k, 0)] = v;
        }
        half
    }

    #[test]
    fn the_four_frames_are_the_four_samples_of_both_passes() {
        let (older, newer) = (pass(1, 2), pass(3, 4));
        let mut out = newer.clone();
        both_passes(&mut out, &older, &newer);
        let lane: Vec<u32> = (0..4).map(|k| out[at(FIRST + k, 0)]).collect();
        assert_eq!(lane, [1, 2, 3, 4]);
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
