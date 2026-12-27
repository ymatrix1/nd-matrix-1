//! The Leslie cabinet routine (`0x1237F8`, run twice per call) as hand written equations.
//!
//! VERIFIED: registers (with their kinds), pointers, flags and memory as the instruction by
//! instruction port left them, recorded as fingerprints (`tests_fw_leslie_eq.rs`,
//! `tests_fw_leslie_native.rs`, single precision and 40 bit).
//!
//! Allocation free.
//!
//! Check: `the_cabinet_stays_as_recorded`, `it_stays_as_recorded_for_other_tap_and_section_counts`.

use super::fw_ext40::Fp;
use super::fw_leslie_core::{dag_next, Core};

/// VERIFIED: the input scale `2^-7`, the word the routine loads at `0x123804`
/// (`tests_fw_leslie_eq.rs`: the recorded state of the typed steps).
///
/// Check: `the_cabinet_stays_as_recorded`, `it_stays_as_recorded_for_other_tap_and_section_counts`.
const INPUT_SCALE: u32 = 0x3c00_0000;

/// A stereo pair `[PEx, PEy]`.
pub(super) type Pair<F> = [F; 2];

#[inline(always)]
pub(super) fn pair<F: Fp>(w: [u32; 2]) -> Pair<F> {
    [F::from_word(w[0]), F::from_word(w[1])]
}

#[inline(always)]
pub(super) fn both<F: Fp>(w: u32) -> Pair<F> {
    [F::from_word(w); 2]
}

#[inline(always)]
pub(super) fn words<F: Fp>(x: Pair<F>) -> [u32; 2] {
    [x[0].to_word(), x[1].to_word()]
}

#[inline(always)]
pub(super) fn mul<F: Fp>(a: Pair<F>, b: Pair<F>) -> Pair<F> {
    [a[0].mul(b[0]), a[1].mul(b[1])]
}

#[inline(always)]
pub(super) fn add<F: Fp>(a: Pair<F>, b: Pair<F>) -> Pair<F> {
    [a[0].add(b[0]), a[1].add(b[1])]
}

#[inline(always)]
pub(super) fn sub<F: Fp>(a: Pair<F>, b: Pair<F>) -> Pair<F> {
    [a[0].sub(b[0]), a[1].sub(b[1])]
}

/// `array::map` written out: the equations are hot and the generic `map` is not always inlined
/// (it showed up as calls in the profile of the `ns4` binary).
pub(super) trait Each<T: Copy> {
    type Out<U>;
    fn each<U>(self, f: impl FnMut(T) -> U) -> Self::Out<U>;
}

macro_rules! each {
    ($($n:literal: $($k:literal)+),+) => {$(
        impl<T: Copy> Each<T> for [T; $n] {
            type Out<U> = [U; $n];
            #[inline(always)]
            fn each<U>(self, mut f: impl FnMut(T) -> U) -> [U; $n] {
                [$(f(self[$k])),+]
            }
        }
    )+};
}

each!(2: 0 1, 4: 0 1 2 3, 5: 0 1 2 3 4);

/// A circular buffer `(B, L)`: `p + step` wrapped as the routine's pointer registers do.
#[derive(Clone, Copy)]
pub(super) struct Ring {
    pub(super) base: u32,
    pub(super) len: u32,
}

impl Ring {
    #[inline(always)]
    pub(super) fn step(self, p: u32, step: u32) -> u32 {
        dag_next(p, step, self.len, self.base)
    }
}

/// The counts and buffers of one cabinet context (one block of two frames per run).
pub(super) struct Context {
    pub(super) st: u32,
    pub(super) io: u32,
    /// Tap pairs after the first (`st - 23`, less one).
    pub(super) taps: u32,
    pub(super) history: Ring,
}

impl Context {
    #[inline(always)]
    pub(super) fn at(&self, offset: i32) -> u32 {
        self.st.wrapping_add(offset as u32)
    }

    /// The work block of the FIR.
    pub(super) fn work(&self) -> u32 {
        self.at(-18)
    }
}

/// What the FIR leaves in the registers that later stages do not overwrite.
pub(super) struct FirEnd {
    pub(super) taps_pointer: u32,
}

impl<F: Fp> Core<F> {
    /// The cabinet routine on the context `I1`, with the signal block at `I0`.
    pub(super) fn cabinet(&mut self) {
        // the processor always sets the pointers and counts this covers
        match self.cabinet_context() {
            Some(c) => self.cabinet_equations(&c),
            None => debug_assert!(false, "cabinet context"),
        }
    }

    /// The context, when the pointer registers and counts are the ones the equations cover.
    pub(super) fn cabinet_context(&self) -> Option<Context> {
        let linear = [0, 1, 2, 8, 9].iter().all(|&k| self.l[k] == 0);
        if !linear || self.m[0] != 0 || self.m[2] != 2 || self.m[9] != 1 {
            return None;
        }
        let st = self.i[1];
        let at = |k: i32| self.rd(st.wrapping_add(k as u32));
        let taps = at(-23).wrapping_sub(1);
        let sections = at(-29).wrapping_sub(1);
        // one block: with more, the work block would reach context words read later
        let covered = at(-1) == 1 && taps <= 64 && (1..=64).contains(&sections);
        covered.then(|| Context {
            st,
            io: self.i[0],
            taps,
            history: Ring {
                base: at(-27),
                len: at(-28),
            },
        })
    }

    fn cabinet_equations(&mut self, c: &Context) {
        self.cabinet_input(c);
        let fir = self.cabinet_fir(c);
        let second = self.cabinet_second_ring(c);
        let end = self.cabinet_cascade(c);
        self.cabinet_registers(c, &fir, second, &end);
    }

    /// Stage 1: the two pairs of the block into the history ring, times `2^-7`.
    fn cabinet_input(&mut self, c: &Context) {
        let scale: Pair<F> = both(INPUT_SCALE);
        let h = c.history.step(self.rd(c.at(-10)), self.rd(c.at(-5)));
        let a = mul(pair(self.ld_w(c.io)), scale);
        let b = mul(pair(self.ld_w(c.io.wrapping_add(2))), scale);
        self.wr2_w(h, words(a));
        self.wr2_w(c.history.step(h, 2), words(b));
    }

    /// Stage 2: the FIR, two interleaved sums over the same taps.
    fn cabinet_fir(&mut self, c: &Context) -> FirEnd {
        let zero: Pair<F> = both(0);
        let mut h = c.history.step(self.rd(c.at(-10)), self.rd(c.at(-4)));
        let mut tp = self.rd(c.at(-21));
        let (mut sum0, mut sum1) = (zero, zero);
        let x0 = self.ld_w(h);
        let k = both::<F>(self.rd(tp));
        h = c.history.step(h, 2);
        tp = tp.wrapping_add(1);
        let mut p0 = mul(pair(x0), k);
        let mut x = self.ld_w(h);
        h = c.history.step(h, 2);
        let mut p1 = mul(pair(x), k);
        let mut k = both::<F>(self.rd(tp));
        tp = tp.wrapping_add(1);
        for _ in 0..c.taps {
            let next0 = mul(pair(x), k);
            sum0 = add(sum0, p0);
            x = self.ld_w(h);
            h = c.history.step(h, 2);
            p0 = next0;
            let next1 = mul(pair(x), k);
            sum1 = add(sum1, p1);
            k = both(self.rd(tp));
            tp = tp.wrapping_add(1);
            p1 = next1;
        }
        let out = c.work();
        self.wr2_w(out, words(add(sum0, p0)));
        self.wr2_w(out.wrapping_add(2), words(add(sum1, p1)));
        FirEnd { taps_pointer: tp }
    }

    /// Stage 3: the second ring is added to the work block. Returns its end pointer.
    fn cabinet_second_ring(&mut self, c: &Context) -> u32 {
        let ring = Ring {
            base: self.rd(c.at(-20)),
            len: self.rd(c.at(-19)),
        };
        let mut r = ring.step(self.rd(c.at(-8)), self.rd(c.at(-3)));
        let p = c.work();
        let a = self.ld_w(p);
        let b = self.ld_w(r);
        r = ring.step(r, 2);
        let s0 = add::<F>(pair(a), pair(b));
        let a = self.ld_w(p.wrapping_add(2));
        let b = self.ld_w(r);
        r = ring.step(r, 2);
        let s1 = add::<F>(pair(a), pair(b));
        self.wr2_w(p, words(s0));
        self.wr2_w(p.wrapping_add(2), words(s1));
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_maps_in_order_like_map() {
        assert_eq!([1, 2, 3, 4, 5].each(|x| x * 2), [2, 4, 6, 8, 10]);
    }

    #[test]
    fn the_boot_contexts_are_covered_and_other_shapes_are_not() {
        let mut c = Core::<f32>::new();
        c.call([0.1, 0.0, 0.1, 0.0]);
        for pointer in [0xB2F2A, 0xB2F2C] {
            c.i[1] = c.rd(pointer);
            assert!(c.cabinet_context().is_some(), "{pointer:#x}");
        }
        c.l[1] = 4;
        assert!(c.cabinet_context().is_none(), "I1 circular");
        c.l[1] = 0;
        c.wr(c.i[1].wrapping_sub(1), 2);
        assert!(c.cabinet_context().is_none(), "two blocks");
    }
}
