//! Bass processor `0x122296`, section 1: the three weighted sums of the ring, the first biquad
//! and the delay line (one frame up to the second oscillator set).
//!
//! The ring frames (`i4` / `i10` pointers from the table at `0xB470C`) are summed with 13, 16 and 7
//! pass dot products; every dot product is the same two lane multiply add chain.

use super::super::Machine;
use super::lane::Lane;
use super::ops::{at, cross, iadd, ldp, op2, op22, set2, swap, w, R};

/// Pointers the frame needs from the call set up.
#[derive(Debug, Clone, Copy)]
#[cfg_attr(test, derive(Default))]
pub(super) struct Ptr {
    pub i2: u32,
    pub i3: u32,
    pub i11: u32,
    pub i10: u32,
}

#[inline(always)]
fn dot<L: Lane>(m: &Machine, r: &mut R, x0: u32, y0: u32, pairs: u32) {
    let res = [
        L::chains(m, |k| x0.wrapping_add(2 * k), y0, pairs, 0),
        L::chains(m, |k| x0.wrapping_add(2 * k), y0, pairs, 1),
    ];
    r[0] = L::add(res[0], res[1]);
    r[16] = L::add(res[1], res[0]);
}

/// Frame part 1: the dot products 1 and 2 with the first biquad between them; leaves `r0`.
pub(super) fn part1<L: Lane>(m: &mut Machine, r: &mut R, p: &Ptr) {
    let i1 = p.i3;
    let mut i10 = m.rd(0xB_33BE);
    ldp(m, r, 1, 0xB_33BA);
    set2!(r, 0, 0xB_32E8);
    op2!(r, iadd, 0, 0, 1);
    let i4 = w(r[0]);
    dot::<L>(m, r, i4, i10, 28);
    i10 = i10.wrapping_add(56);
    let m3 = m.rd(0xB_33BC);
    L::load_pair(m, r, 1, at(p.i2, -32));
    set2!(r, 2, 0);
    swap!(r, 2, 1);
    cross!(r, 2, 1);
    op2!(r, L::add, 1, 1, 2);
    op2!(r, L::add, 0, 0, 1);
    L::load_both(m, r, 3, at(i1, 11));
    L::load_pair(m, r, 12, at(p.i3, 16));
    op2!(r, L::mul, 8, 0, 3);
    L::load_both(m, r, 4, at(i1, 12));
    L::load_pair(m, r, 11, at(p.i3, 18));
    op22!(r, L::mul, 13, 0, 4; L::add, 5, 8, 12);
    L::load_both(m, r, 6, at(i1, 13));
    L::load_both(m, r, 3, at(i1, 14));
    op22!(r, L::mul, 12, 3, 5; L::add, 11, 11, 13);
    L::load_both(m, r, 7, at(i1, 15));
    op22!(r, L::mul, 3, 0, 6; L::sub, 6, 11, 12);
    op2!(r, L::mul, 2, 7, 5);
    L::store_pair(m, r, 6, at(p.i3, 16));
    op2!(r, L::sub, 6, 3, 2);
    op2!(r, L::pass, 10, 5, 5);
    L::store_pair(m, r, 6, at(p.i3, 18));
    i10 = i10.wrapping_add(24);
    ldp(m, r, 1, 0xB_33BA);
    set2!(r, 0, 0xB_32F4);
    op2!(r, iadd, 0, 0, 1);
    let i4 = w(r[0]);
    dot::<L>(m, r, i4, i10, 34);
    let i6 = at(p.i2, -28);
    L::load_pair(m, r, 1, i6.wrapping_add(m3));
    set2!(r, 2, 0);
    swap!(r, 2, 1);
    cross!(r, 2, 1);
    op2!(r, L::add, 1, 1, 2);
    op2!(r, L::add, 0, 0, 1);
    op2!(r, L::add, 0, 0, 10);
}

#[cfg(test)]
mod tests {
    use super::super::lane::{Exact, Fast};
    use super::super::tests::seeded;
    use super::*;

    #[test]
    fn a_zero_window_gives_zero_and_the_fast_chain_is_close_to_the_exact_one() {
        let z = Machine::new();
        let xs = |k| 0xB_4000 + k;
        assert_eq!(Exact::chains(&z, xs, 0xC_0200, 4, 0), 0);
        assert_eq!(Fast::chains(&z, xs, 0xC_0200, 4, 0), 0);
        let m = seeded(7);
        let v = f64::from_bits(Fast::chains(&m, xs, 0xC_0200, 4, 0));
        let e = f64::from(f32::from_bits(Exact::word(Exact::chains(
            &m, xs, 0xC_0200, 4, 0,
        ))));
        assert!((v - e).abs() <= 1e-6 * v.abs().max(1e-30), "{v} {e}");
    }
}
