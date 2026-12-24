//! The arithmetic of a lane: the exact 40 bit float of the firmware ([`Exact`], see
//! [`super::super::exact`]) or unrounded `f64` ([`Fast`], see [`super::fastops`]). The float sections
//! of every routine are written once over this trait. Registers hold `f64` bits in both.

use super::super::exact;
use super::super::Machine;
use super::fastops;
use super::ops::{w, R};

/// Float operations, memory transfers and flag tests of one arithmetic.
pub(super) trait Lane {
    fn mul(a: u64, b: u64) -> u64;
    fn add(a: u64, b: u64) -> u64;
    fn sub(a: u64, b: u64) -> u64;
    fn pass(a: u64, b: u64) -> u64;
    /// `float x by scale` (`a` holds the integer word, `b` the scale word).
    fn floatby(a: u64, b: u64) -> u64;
    /// `clip a by b`: `a` limited to `+-|b|`.
    fn clip(a: u64, b: u64) -> u64;
    /// The `gt` condition of a float result: above zero.
    fn positive(v: u64) -> bool;
    /// The `lt` condition of a float result: below zero.
    fn negative(v: u64) -> bool;
    /// Register value of a stored float word.
    fn constant(word: u32) -> u64;
    /// Stored word of a register value.
    fn word(v: u64) -> u32;

    /// Loads the float word pair at `a` into register `d` (PEx) and its twin (PEy).
    #[inline(always)]
    fn load_pair(m: &Machine, r: &mut R, d: usize, a: u32) {
        r[d] = Self::constant(m.rd(a));
        r[16 + d] = Self::constant(m.rd(a.wrapping_add(1)));
    }

    /// Float words `a + 1`, `a` into register `d` (PEx) and its twin (PEy).
    #[inline(always)]
    fn load_swapped(m: &Machine, r: &mut R, d: usize, a: u32) {
        r[16 + d] = Self::constant(m.rd(a));
        r[d] = Self::constant(m.rd(a.wrapping_add(1)));
    }

    /// Loads the float word at `a` into both lanes of register `d`.
    #[inline(always)]
    fn load_both(m: &Machine, r: &mut R, d: usize, a: u32) {
        both(r, d, Self::constant(m.rd(a)));
    }

    /// Stores two register values at `a`, `a + 1`.
    #[inline(always)]
    fn store_two(m: &mut Machine, a: u32, x: u64, y: u64) {
        m.wr(a, Self::word(x));
        m.wr(a.wrapping_add(1), Self::word(y));
    }

    /// Stores register `s` (PEx) at `a` and its twin (PEy) at `a + 1`.
    #[inline(always)]
    fn store_pair(m: &mut Machine, r: &R, s: usize, a: u32) {
        Self::store_two(m, a, r[s], r[16 + s]);
    }

    /// Stores register `s` of PEy at `a` and of PEx at `a + 1`.
    #[inline(always)]
    fn store_swapped(m: &mut Machine, r: &R, s: usize, a: u32) {
        Self::store_two(m, a, r[16 + s], r[s]);
    }

    /// Whether the product of these stored words adds nothing to a chain: a zero factor with a
    /// finite partner.
    #[inline(always)]
    fn inert(x: u32, y: u32) -> bool {
        let (a, b) = (x & 0x7F80_0000, y & 0x7F80_0000);
        (a == 0 || b == 0) && a != 0x7F80_0000 && b != 0x7F80_0000
    }

    /// Sum of `pairs` products of the words at `xs(k)` and `y` for lane `lane`: the even pairs
    /// accumulate in one chain and the odd ones in another; the result is `even + odd`. An
    /// [`Lane::inert`] product leaves a chain that is not `-0` as it is, so that step is skipped.
    #[inline(always)]
    fn chains<X: Fn(u32) -> u32>(m: &Machine, xs: X, y: u32, pairs: u32, lane: u32) -> u64 {
        let mut sums = [0u64; 2];
        for k in 0..pairs {
            let (yw, xv) = (
                m.rd(y.wrapping_add(2 * k + lane)),
                m.rd(xs(k).wrapping_add(lane)),
            );
            let sum = &mut sums[(k & 1) as usize];
            if Self::inert(xv, yw) && *sum != 1 << 63 {
                continue;
            }
            *sum = Self::add(*sum, Self::mul(Self::constant(xv), Self::constant(yw)));
        }
        Self::add(sums[0], sums[1])
    }
}

/// Both lanes of register `d` set to the register value `v`.
#[inline(always)]
pub(super) fn both(r: &mut R, d: usize, v: u64) {
    r[d] = v;
    r[16 + d] = v;
}

/// The firmware's 40 bit float.
pub(super) struct Exact;

impl Lane for Exact {
    #[inline(always)]
    fn mul(a: u64, b: u64) -> u64 {
        exact::mul(a, b)
    }
    #[inline(always)]
    fn add(a: u64, b: u64) -> u64 {
        exact::add(a, b)
    }
    #[inline(always)]
    fn sub(a: u64, b: u64) -> u64 {
        exact::sub(a, b)
    }
    #[inline(always)]
    fn pass(a: u64, _b: u64) -> u64 {
        exact::pass(a)
    }
    #[inline(always)]
    fn floatby(a: u64, b: u64) -> u64 {
        exact::float_by(w(a) as i32, w(b) as i32)
    }
    #[inline(always)]
    fn clip(a: u64, b: u64) -> u64 {
        exact::clip(a, b)
    }
    #[inline(always)]
    fn positive(v: u64) -> bool {
        v >> 63 == 0 && (v >> 52) & 0x7FF != 0
    }
    #[inline(always)]
    fn negative(v: u64) -> bool {
        v >> 63 == 1 && (v >> 52) & 0x7FF != 0
    }
    #[inline(always)]
    fn constant(word: u32) -> u64 {
        exact::ld(word)
    }
    #[inline(always)]
    fn word(v: u64) -> u32 {
        exact::st(v)
    }
}

/// Unrounded `f64` (not bit identical).
pub(super) struct Fast;

impl Lane for Fast {
    /// Any zero factor, also against Inf or NaN.
    #[inline(always)]
    fn inert(x: u32, y: u32) -> bool {
        x & 0x7F80_0000 == 0 || y & 0x7F80_0000 == 0
    }
    #[inline(always)]
    fn mul(a: u64, b: u64) -> u64 {
        fastops::ffmul(a, b)
    }
    #[inline(always)]
    fn add(a: u64, b: u64) -> u64 {
        fastops::ffadd(a, b)
    }
    #[inline(always)]
    fn sub(a: u64, b: u64) -> u64 {
        fastops::ffsub(a, b)
    }
    #[inline(always)]
    fn pass(a: u64, _b: u64) -> u64 {
        a
    }
    #[inline(always)]
    fn floatby(a: u64, b: u64) -> u64 {
        fastops::ffloatby(a, b)
    }
    #[inline(always)]
    fn clip(a: u64, b: u64) -> u64 {
        let (x, limit) = (f64::from_bits(a), f64::from_bits(b).abs());
        if x.abs() <= limit {
            a
        } else {
            limit.copysign(x).to_bits()
        }
    }
    #[inline(always)]
    fn positive(v: u64) -> bool {
        f64::from_bits(v) > 0.0
    }
    #[inline(always)]
    fn negative(v: u64) -> bool {
        f64::from_bits(v) < 0.0
    }
    #[inline(always)]
    fn constant(word: u32) -> u64 {
        fastops::ld(word)
    }
    #[inline(always)]
    fn word(v: u64) -> u32 {
        fastops::st(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zero_against_inf_is_computed_exactly_and_skipped_fast() {
        let inf = f32::INFINITY.to_bits();
        assert!(Exact::inert(0, 1.0f32.to_bits()) && Fast::inert(0, 1.0f32.to_bits()));
        assert!(!Exact::inert(0, inf) && Fast::inert(0, inf));
        assert!(!Exact::inert(1.0f32.to_bits(), inf) && !Fast::inert(1.0f32.to_bits(), inf));
    }

    #[test]
    fn both_arithmetics_agree_on_the_flags_and_the_clip() {
        for x in [-2.0f32, -0.5, -0.0, 0.0, 0.5, 2.0] {
            let (e, f) = (Exact::constant(x.to_bits()), Fast::constant(x.to_bits()));
            assert_eq!(Exact::positive(e), Fast::positive(f), "{x}");
            assert_eq!(Exact::negative(e), Fast::negative(f), "{x}");
            let one = 1.0f32.to_bits();
            assert_eq!(
                Exact::word(Exact::clip(e, Exact::constant(one))),
                Fast::word(Fast::clip(f, Fast::constant(one))),
                "{x}"
            );
        }
    }
}
