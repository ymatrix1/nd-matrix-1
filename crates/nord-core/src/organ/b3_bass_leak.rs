//! Periodic tonewheel leakage of the B3 Bass, the ARM routine `0xC00BD9E0` (opt-in,
//! `--b3-bass-leak on`).
//!
//! Spec: `docs/specs/organ-engine.md` section 3.1.9. Research:
//! `docs/research/organ-bass-allocator.md` s5.
//!
//! For each item (16' and 8') the routine adds a matrix sum of the item's window sums to its
//! window words, also for wheels no key sounds, and sends the words whose leak changed:
//!
//! `leak[w] = sum_s M[s][w] * acc[s] >> shift`
//!
//! | Tonewheel Mode | `shift` | source wheels `s` of the item |
//! |---|---|---|
//! | Clean | no leakage | none |
//! | Vintage 1 | 14 | `s >= w - 12` |
//! | Vintage 2 | 12 | all |
//!
//! Only destination wheels 24 and up leak. The key routines then write `acc + leak`. `M` is read
//! from the user's OS file (D128). Nothing here allocates after [`Leak::new`].
//!
//! The Tonewheel Mode is the global setting of the Sound menu, not part of a program.
//!
//! VERIFIED: the words equal the ARM's in all three modes
//! (`tools/arm_bass_alloc_oracle.py --leak --mode 0|1|2`, research s4).

use super::b3_bass_tables::{LEAK_COLUMNS, WHEELS};
use super::b3_wheel_law::{VINTAGE1_REACH, VINTAGE1_SHIFT, VINTAGE2_SHIFT};
use crate::engine::TonewheelMode;

/// Ticks of 24 kHz between two runs of the routine (10 ms).
///
/// VERIFIED (run): the gaps between the ARM's runs have the common divisor 240
/// (`tools/arm_bass_alloc_oracle.py --golden --leak --mode 1`; the run ticks are pinned in
/// `tests::the_period_is_the_common_divisor_of_the_arm_run_ticks`).
/// ASSUMED: the phase (runs at multiples of 240 of our clock).
pub(super) const PERIOD: u64 = 240;
/// First destination wheel.
///
/// VERIFIED: the value of the ARM global `0xC05415E4`; with it every write equals the ARM's
/// (`tools/arm_bass_alloc_oracle.py --leak --mode 1|2`).
const FIRST_DEST: usize = 24;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Leak {
    matrix: Vec<u8>,
    mode: TonewheelMode,
    /// Leak of each window word as last sent.
    words: [[i32; WHEELS]; 2],
    /// Something changed since the last run.
    pending: bool,
    /// Period the clock was in at the last tick.
    slot: Option<u64>,
}

impl Leak {
    /// Off (Clean) until [`Leak::set_mode`].
    pub(super) fn new(matrix: Vec<u8>) -> Self {
        Self {
            matrix,
            mode: TonewheelMode::Clean,
            words: [[0; WHEELS]; 2],
            pending: false,
            slot: None,
        }
    }

    pub(super) fn set_mode(&mut self, mode: TonewheelMode) {
        if mode != self.mode {
            self.mode = mode;
            self.pending = true;
        }
    }

    /// The window sums changed.
    pub(super) fn mark(&mut self) {
        self.pending = true;
    }

    /// Leak held on window word `at` of `item`.
    pub(super) fn of(&self, item: usize, at: usize) -> i32 {
        self.words[item][at]
    }

    /// Advances the 24 kHz clock; `true` when the routine runs now.
    pub(super) fn due(&mut self, now: u64) -> bool {
        let slot = now / PERIOD;
        let crossed = self.slot.replace(slot).is_some_and(|last| last != slot);
        let run = crossed && self.pending;
        if run {
            self.pending = false;
        }
        run
    }

    fn value(&self, first: usize, acc: &[i32], wheel: usize) -> i32 {
        let (shift, reach) = match self.mode {
            TonewheelMode::Clean => return 0,
            TonewheelMode::Vintage1 => (VINTAGE1_SHIFT, VINTAGE1_REACH),
            TonewheelMode::Vintage2 => (VINTAGE2_SHIFT, WHEELS),
        };
        let from = first.max(wheel.saturating_sub(reach));
        let column = wheel - FIRST_DEST;
        // 32 bit multiply accumulate and arithmetic shift, as the ARM
        let sum = (from..first + acc.len()).fold(0i32, |sum, source| {
            let m = i32::from(self.matrix[source * LEAK_COLUMNS + column]);
            sum.wrapping_add(m.wrapping_mul(acc[source - first]))
        });
        sum >> shift
    }

    /// One run over `item`, whose window starts at wheel `first` and holds the sums `acc`:
    /// `write(at, sum + leak)` for every word whose leak changed.
    pub(super) fn run(
        &mut self,
        item: usize,
        first: usize,
        acc: &[i32],
        mut write: impl FnMut(usize, i32),
    ) {
        for wheel in FIRST_DEST.max(first)..first + acc.len() {
            let at = wheel - first;
            let leak = self.value(first, acc, wheel);
            if leak != self.words[item][at] {
                self.words[item][at] = leak;
                write(at, acc[at].wrapping_add(leak));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::b3_bass_tables::LEAK_ROWS;
    use super::*;

    /// Made up matrix: source wheel 24 leaks 4 into wheel 25, source wheel 60 leaks 2 into it.
    fn leak(mode: TonewheelMode) -> Leak {
        let mut m = vec![0u8; LEAK_ROWS * LEAK_COLUMNS];
        m[24 * LEAK_COLUMNS + 1] = 4;
        m[60 * LEAK_COLUMNS + 1] = 2;
        m[24 * LEAK_COLUMNS] = 1;
        let mut l = Leak::new(m);
        l.set_mode(mode);
        l
    }

    fn run(l: &mut Leak, acc: &[i32]) -> Vec<(usize, i32)> {
        let mut out = Vec::new();
        l.run(0, 0, acc, |at, v| out.push((at, v)));
        out
    }

    fn sums() -> [i32; 68] {
        let mut acc = [0; 68];
        acc[24] = 1 << 14;
        acc[60] = 1 << 14;
        acc
    }

    #[test]
    fn each_mode_sums_its_sources_with_its_shift() {
        assert!(run(&mut leak(TonewheelMode::Clean), &sums()).is_empty());
        // Vintage 1 reaches down to wheel 13 and up to the end: both sources, >> 14
        let w = run(&mut leak(TonewheelMode::Vintage1), &sums());
        assert_eq!(w, vec![(24, (1 << 14) + 1), (25, 6)]);
        let w = run(&mut leak(TonewheelMode::Vintage2), &sums());
        assert_eq!(w, vec![(24, (1 << 14) + 4), (25, 24)]);
    }

    #[test]
    fn a_word_is_sent_only_when_its_leak_changes_and_clean_takes_it_back() {
        let mut l = leak(TonewheelMode::Vintage1);
        assert_eq!(run(&mut l, &sums()).len(), 2);
        assert!(run(&mut l, &sums()).is_empty());
        assert_eq!(l.of(0, 25), 6);
        l.set_mode(TonewheelMode::Clean);
        assert_eq!(run(&mut l, &sums()), vec![(24, 1 << 14), (25, 0)]);
        assert_eq!(l.of(0, 25), 0);
    }

    /// The ticks of the ARM's leakage runs in `tools/arm_bass_alloc_oracle.py --golden --leak
    /// --mode 1` (OS v1.66), relative to the first: their common divisor is the period.
    #[test]
    fn the_period_is_the_common_divisor_of_the_arm_run_ticks() {
        const RUNS: [u64; 20] = [
            0, 240, 480, 720, 1200, 1440, 1680, 1920, 2400, 2640, 2880, 3120, 3600, 3840, 4080,
            4320, 4800, 5040, 5280, 5520,
        ];
        let gcd = |mut a: u64, mut b: u64| {
            while b != 0 {
                (a, b) = (b, a % b);
            }
            a
        };
        assert_eq!(RUNS.into_iter().fold(0, gcd), PERIOD);
    }

    #[test]
    fn it_runs_at_the_next_period_boundary_after_a_change() {
        let mut l = leak(TonewheelMode::Clean);
        assert!(!l.due(1000), "the first tick only records the period");
        l.mark();
        assert!(!l.due(1100));
        assert!(l.due(1200));
        assert!(!l.due(1440), "nothing changed since");
        l.set_mode(TonewheelMode::Clean);
        assert!(!l.due(1680), "the same mode changes nothing");
    }
}
