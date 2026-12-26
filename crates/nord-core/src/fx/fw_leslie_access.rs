//! The pair accesses of the typed Leslie port (`fw_leslie_typed_*.rs`), a submodule of the
//! register machine of `fw_leslie_core.rs`.
//!
//! The typed steps inline a pair access about 700 times, so what is inlined is only the direct
//! table hit; everything else (a pair that one window does not serve, or a machine without a
//! table) is a cold call. Smaller step code, same words (`docs/research/fw-leslie-speed.md`).
//!
//! No allocation.

use super::fw_ext40::Fp;
use super::fw_leslie_core::{Core, NO_SLOT, PAIR_BIT};

impl<F: Fp> Core<F> {
    /// Index of the pair at `a` from the direct table, when the table serves both words.
    #[inline(always)]
    fn table_pair(&self, a: u32) -> Option<usize> {
        match self.fast.get(a.wrapping_sub(self.fast_lo) as usize) {
            Some(&i) if i != NO_SLOT && i & PAIR_BIT != 0 => Some((i & !PAIR_BIT) as usize),
            _ => None,
        }
    }

    /// Pair load as words (the typed port): the same words as [`Core::ld`].
    #[inline(always)]
    pub(super) fn ld_w(&self, a: u32) -> [u32; 2] {
        if let Some(s) = self.table_pair(a) {
            if let Some(&[x, y]) = self.mem.get(s..s + 2) {
                return [x, y];
            }
        }
        self.ld_w_slow(a)
    }

    #[cold]
    #[inline(never)]
    fn ld_w_slow(&self, a: u32) -> [u32; 2] {
        match self.pidx(a) {
            Some(s) => [self.mem[s], self.mem[s + 1]],
            None => [self.rd(a), self.rd(a.wrapping_add(1))],
        }
    }

    /// Store of a pair of words (the typed port): the same stores as [`Core::wr2`].
    #[inline(always)]
    pub(super) fn wr2_w(&mut self, a: u32, p: [u32; 2]) {
        if let Some(s) = self.table_pair(a) {
            if let Some(d) = self.mem.get_mut(s..s + 2) {
                d.copy_from_slice(&p);
                return;
            }
        }
        self.wr2_w_slow(a, p);
    }

    #[cold]
    #[inline(never)]
    fn wr2_w_slow(&mut self, a: u32, p: [u32; 2]) {
        match self.pidx(a) {
            Some(s) => {
                self.mem[s] = p[0];
                self.mem[s + 1] = p[1];
            }
            None => {
                self.wr(a, p[0]);
                self.wr(a.wrapping_add(1), p[1]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_hit_and_the_cold_path_move_the_same_words() {
        // one window: the pair at 10 is a table hit, the pair at 13 leaves the window
        let mut c = Core::<f32>::blank(&[(10, 4)]);
        assert_eq!(c.table_pair(10), Some(0));
        assert_eq!((c.table_pair(13), c.table_pair(9)), (None, None));
        c.wr2_w(10, [1, 2]);
        c.wr2_w(13, [3, 4]);
        c.wr2_w(9, [5, 6]);
        assert_eq!(c.ld_w(10), [6, 2]);
        assert_eq!(c.ld_w(12), [0, 3]);
        assert_eq!((c.ld_w(13), c.ld_w(9)), ([3, 0], [0, 6]));
        assert_eq!(c.stray(), 2, "the words outside the window are dropped");
    }
}
