//! The Leslie processor after its rotor section, `0x12592F..=0x126366` (steps 301 to 1440),
//! written as equations. This file holds the order of the stages and the ones before the cabinet:
//! input mix, peak follower, input filter, drive ramps and the drive shaper. The rotors are in
//! `fw_leslie_eq_taps.rs`, the delay writes, mix and output filters in `fw_leslie_eq_out.rs`.
//!
//! Pointer and modifier registers are updated where the steps update them; the data registers are
//! set once, at the end, to what the steps leave. Values that the firmware passes through memory
//! go through memory here too (the 40 bit path keeps more bits in a register than in a word).
//! VERIFIED: the recorded state of the tagged port after every call (`tests_fw_leslie_native.rs`,
//! `tests_fw_leslie_eq.rs`).
//!
//! No allocation.
//!
//! Check: `every_ring_and_drive_word_stays_as_recorded`, `forty_bit_states_stay_as_recorded`,
//! `random_rotor_words_stay_as_recorded`.

use super::fw_ext40::Fp;
use super::fw_leslie_core::{dag_next, Core};
use super::fw_leslie_eq_cabinet::{add, both, mul, pair, sub, words, Each, Pair};
use super::fw_leslie_ops::{deposit, extract, ffix_word};

/// The pair of samples the input stages work on, and what the shaper leaves for the cabinet.
const FIRST: u32 = 0xB4C7C;
const SHAPED: u32 = 0xB4850;
/// The second source mixed into the input: its pointer word, and the offset of the second block.
const SIDE_INPUT: u32 = 0xB00E5;
const SIDE_OFFSET: u32 = 20;
/// Pointer words of the two cabinet calls (`I8`, `I1`).
const CABINET: [(u32, u32, u32); 2] = [(SHAPED, 0xB2F29, 0xB2F2A), (FIRST, 0xB2F2B, 0xB2F2C)];
/// The drive shaper's input limit, the largest float below 1.
const SHAPER_LIMIT: u32 = 0x3F7F_FFFE;
/// The float 1.0.
pub(super) const ONE: u32 = 0x3F80_0000;

/// `FLOAT w BY -31`.
#[inline(always)]
pub(super) fn float31<F: Fp>(w: u32) -> F {
    F::from_f64(f64::from(w as i32) * 2f64.powi(-31))
}

/// `CLIP x BY limit`.
#[inline(always)]
pub(super) fn clip<F: Fp>(x: F, limit: F) -> F {
    let (p, q) = (x.to_f64(), limit.to_f64().abs());
    F::from_f64(if p.abs() <= q { p } else { q.copysign(p) })
}

/// The larger of two values as `COMP` and `IF GE` pick it (`b` only when `a` is less).
#[inline(always)]
fn larger<F: Fp>(a: F, b: F) -> F {
    if a.to_f64() < b.to_f64() {
        b
    } else {
        a
    }
}

impl<F: Fp> Core<F> {
    /// The float pair at `a`.
    #[inline(always)]
    pub(super) fn at(&self, a: u32) -> Pair<F> {
        pair(self.ld_w(a))
    }

    /// The word at `a`, broadcast to both elements.
    #[inline(always)]
    pub(super) fn cast(&self, a: u32) -> Pair<F> {
        both(self.rd(a))
    }

    #[inline(always)]
    pub(super) fn put(&mut self, a: u32, x: Pair<F>) {
        self.wr2_w(a, words(x));
    }

    /// `Ik + step`, wrapped by the circular buffer of register `k`.
    #[inline(always)]
    pub(super) fn wrapped(&self, k: usize, step: u32) -> u32 {
        dag_next(self.i[k], step, self.l[k], self.b[k])
    }

    /// Post-modify of `Ik`: returns the address and steps the pointer.
    #[inline(always)]
    pub(super) fn post(&mut self, k: usize, step: u32) -> u32 {
        let a = self.i[k];
        self.i[k] = self.wrapped(k, step);
        a
    }

    /// Steps 301 to 1440.
    pub(super) fn main_equations(&mut self) {
        self.input_mix();
        self.input_filter();
        self.drive();
        for (io, i8, i1) in CABINET {
            self.i[0] = io;
            self.i[8] = self.rd(i8);
            self.i[1] = self.rd(i1);
            self.cabinet();
        }
        self.cabinet_filter();
        self.delay_write_a();
        self.rotor_a_taps();
        self.delay_write_b();
        self.rotor_b_taps();
        self.mix();
        let eq = self.output_filters();
        self.output(eq);
    }

    /// Steps 301 to 326: the input pair (left lane) and the second source, and the peak follower.
    fn input_mix(&mut self) {
        let m2 = self.m[2];
        let a = self.post(2, m2);
        let in0 = self.at(a);
        let a = self.post(2, m2);
        let in1 = self.at(a);
        let gain = pair(self.r_words(4));
        let a = self.post(4, m2);
        let g0 = mul(self.at(a), gain);
        let a = self.post(4, m2);
        let g1 = mul(self.at(a), gain);
        self.i[4] = self.rd(SIDE_INPUT);
        self.i[5] = self.wrapped(4, SIDE_OFFSET);
        let (p, q) = (self.i[4], self.i[5]);
        let s0 = add(
            self.at(p.wrapping_add(self.m[0])),
            self.at(q.wrapping_add(self.m[0])),
        );
        let s1 = add(self.at(p.wrapping_add(m2)), self.at(q.wrapping_add(m2)));
        let x0 = add([s0[0], s1[0]], [in0[0], g0[0]]);
        let x1 = add([s0[1], s1[1]], [in1[0], g1[0]]);

        let at = self.i[0].wrapping_sub(14);
        let decay = self.cast(self.i[1].wrapping_sub(12));
        let held = mul(self.at(at), decay);
        let peak = [0, 1].each(|c| {
            let abs = |x: F| F::from_f64(x.to_f64().abs());
            larger(larger(abs(x0[c]), abs(x1[c])), held[c])
        });
        self.put(at, peak);
        self.input = [x0, x1];
    }

    /// Steps 327 to 364: the input biquad (one state, the two pairs in order), the two drive
    /// ramps and the table pointers of the drive.
    fn input_filter(&mut self) {
        let (i0, i1) = (self.i[0], self.i[1]);
        let k: [Pair<F>; 5] = [32, 31, 30, 29, 28].each(|o| self.cast(i1.wrapping_sub(o)));
        let mut s1 = self.at(i0.wrapping_sub(27));
        let mut s2 = self.at(i0.wrapping_sub(25));
        for (n, x) in self.input.into_iter().enumerate() {
            let y = add(mul(x, k[0]), s1);
            s1 = sub(add(mul(x, k[1]), s2), mul(k[3], y));
            s2 = sub(mul(x, k[2]), mul(k[4], y));
            self.input[n] = y;
        }
        self.put(i0.wrapping_sub(27), s1);
        self.put(i0.wrapping_sub(25), s2);
        self.put(FIRST, self.input[0]);
        self.put(FIRST + 2, self.input[1]);

        let rate = self.cast(i1.wrapping_add(15));
        for o in [3, 7] {
            let target = self.at(i0.wrapping_add(o));
            let state = self.at(i0.wrapping_add(o + 2));
            let next = add(target, mul(sub(state, target), rate));
            self.ramps[usize::from(o == 7)] = next;
        }
        self.put(i0.wrapping_add(5), self.ramps[0]);
        self.put(i0.wrapping_add(9), self.ramps[1]);
        self.i[4] = self.rd(i1.wrapping_add(11));
        self.i[5] = self.rd(i1.wrapping_add(13));
        self.i[6] = self.rd(i1.wrapping_add(12));
    }

    /// Steps 365 to 479: the four curves at the ramp positions, then the two shaper passes.
    fn drive(&mut self) {
        let fixed = self
            .ramps
            .each(|r| [0, 1].each(|c| ffix_word(r[c].to_f64(), 31)));
        let index = fixed.each(|n| n.each(|w| extract(w, 24, 8, false)));
        [self.m[3], self.m[4]] = index[0];
        [self.m[5], self.m[6]] = index[1];
        // weights `[1 - f, f]` of each element of each ramp
        let weights = fixed.each(|n| {
            n.each(|w| {
                let f: F = float31(deposit(w, 7, 24));
                [F::from_word(ONE).sub(f), f]
            })
        });
        // one curve: the two elements interpolated at their own addresses and weights
        let curve = |core: &Self, a: [u32; 2], w: [Pair<F>; 2]| {
            let t = [0, 1].each(|c| mul(core.at(a[c]), w[c]));
            [t[0][0].add(t[0][1]), t[1][0].add(t[1][1])]
        };
        let (i4, i5, i6) = (self.i[4], self.i[5], self.i[6]);
        let m = self.m;
        let at = |base: u32, k: usize| base.wrapping_add(m[k]);
        let gain0 = curve(self, [at(i4, 0); 2], weights[0]);
        let gain1 = curve(self, [at(i4, 5), at(i4, 6)], weights[1]);
        let post0 = curve(self, [at(i5, 3), at(i5, 4)], weights[0]);
        let post1 = curve(self, [at(i6, 5), at(i6, 6)], weights[1]);

        let i0 = self.i[0];
        self.i[2] = self.rd(i0.wrapping_add(14));
        self.shaper_pass(self.input, gain0, post0, SHAPED);
        let x = [self.at(FIRST), self.at(FIRST + 2)];
        self.i[2] = self.rd(i0.wrapping_add(14));
        self.shaper_pass(x, gain1, post1, FIRST);
    }

    /// One pass of the drive shaper over two pairs: clip, table lookup with linear
    /// interpolation, output gain; stored at `out`.
    #[inline(always)]
    fn shaper_pass(&mut self, x: [Pair<F>; 2], gain: Pair<F>, post: Pair<F>, out: u32) {
        let limit = F::from_word(SHAPER_LIMIT);
        let mut index = [[0u32; 2]; 2];
        let y = [0, 1].each(|n| {
            let v = mul(x[n], gain);
            let fixed = [0, 1].each(|c| ffix_word(clip(v[c], limit).to_f64(), 31));
            index[n] = fixed.each(|w| extract(w, 22, 10, true));
            let out: Pair<F> = [0, 1].each(|c| {
                let f: F = float31(deposit(fixed[c], 9, 22));
                let t = self.at(self.i[2].wrapping_add(index[n][c]));
                t[0].sub(f.mul(t[0])).add(f.mul(t[1]))
            });
            mul(out, post)
        });
        [self.m[4], self.m[6]] = index[0];
        [self.m[3], self.m[5]] = index[1];
        self.put(out, y[0]);
        self.put(out + 2, y[1]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_limits_both_signs_and_the_larger_value_wins() {
        assert_eq!(clip(2.0f32, 1.0), 1.0);
        assert_eq!(clip(-2.0f32, -1.0), -1.0);
        assert_eq!(clip(0.5f32, 1.0), 0.5);
        assert_eq!((larger(1.0f32, 2.0), larger(3.0f32, 2.0)), (2.0, 3.0));
    }

    #[test]
    fn a_post_modify_returns_the_old_address() {
        let mut c = Core::<f32>::new();
        (c.i[2], c.l[2]) = (100, 0);
        assert_eq!((c.post(2, 2), c.i[2]), (100, 102));
    }
}
