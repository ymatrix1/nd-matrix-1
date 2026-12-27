//! The stages of the Leslie processor after the cabinet: its filter (steps 488 to 512), the two
//! delay line writes (513 to 528 and 929 to 962), the tap mix (1209 to 1292), the output filters
//! (1293 to 1412) and the output with the registers the routine leaves (1413 to 1440).
//!
//! VERIFIED: the recorded state of the tagged port after every call (`tests_fw_leslie_native.rs`,
//! `tests_fw_leslie_eq.rs`).
//!
//! No allocation.
//!
//! Check: `every_ring_and_drive_word_stays_as_recorded`, `forty_bit_states_stay_as_recorded`,
//! `random_rotor_words_stay_as_recorded`.

use super::fw_ext40::Fp;
use super::fw_leslie_core::{Core, V};
use super::fw_leslie_eq_cabinet::{add, mul, pair, sub, Each, Pair};
use super::fw_leslie_eq_taps::TAPS;

/// The row pointer words of the cabinet filter's part and delay A.
const A_STATE: u32 = 0xB4862;
/// Delay line A: read pointers, write pointers (kept), lengths.
const A_READ: u32 = 0xB4858;
const A_WRITE: u32 = 0xB485A;
const A_LENGTH: u32 = 0xB485C;
/// Delay line B, the same three, and the state pointers of the rotor B part.
const B_READ: u32 = 0xB4C84;
const B_WRITE: u32 = 0xB4C86;
const B_LENGTH: u32 = 0xB4C88;
const B_STATE: u32 = 0xB4CB4;
/// The mix results: two pairs per side, and the four pairs fed back into delay line B.
const MIXED: [u32; 2] = [0xB4C7C, 0xB4C80];
const FEEDBACK: u32 = 0xB4CAA;
/// Saved caller pointer, row pointers and lengths of the output.
const SAVED_I0: u32 = 0xB4CCC;
const ROWS: u32 = 0xB4CCE;
const OUT_LENGTH: u32 = 0xB4CCA;

/// The last values of one output filter run that stay in registers.
#[derive(Clone, Copy)]
pub(super) struct Kept<F> {
    /// The input of the second stage (`r8`, `r9`), its `mix * input` (`r10`, `r11`), its
    /// `c3 * y` (`r12`, `r13`) and its mix words (`r14`, `r15`).
    x: [Pair<F>; 2],
    dry: [Pair<F>; 2],
    feedback: [Pair<F>; 2],
    mix: [[u32; 2]; 2],
}

impl<F: Fp> Core<F> {
    /// The pair of pointer words at `a` into `(I[k], I[k + 1])`.
    #[inline(always)]
    fn point(&mut self, k: usize, a: u32) {
        [self.i[k], self.i[k + 1]] = [self.rd(a), self.rd(a + 1)];
    }

    /// Steps 488 to 512: the biquad after the cabinet, one state, the two pairs in order
    /// through memory.
    pub(super) fn cabinet_filter(&mut self) {
        let x = [self.at(0xB4850), self.at(0xB4852)];
        self.point(0, ROWS);
        let (i0, i1) = (self.i[0], self.i[1]);
        for (n, x) in x.into_iter().enumerate() {
            let k: [Pair<F>; 5] = [23, 22, 21, 20, 19].each(|o| self.cast(i1.wrapping_sub(o)));
            let s1 = self.at(i0.wrapping_sub(18));
            let s2 = self.at(i0.wrapping_sub(16));
            let y = add(mul(x, k[0]), s1);
            let next = sub(add(s2, mul(x, k[1])), mul(k[3], y));
            self.put(i0.wrapping_sub(18), next);
            let next = sub(mul(x, k[2]), mul(k[4], y));
            self.put(i0.wrapping_sub(16), next);
            self.input[n] = y;
        }
    }

    /// Steps 513 to 528: the filtered pairs, left elements and right elements apart, into the
    /// two lines of delay A.
    pub(super) fn delay_write_a(&mut self) {
        self.point(0, A_STATE);
        self.point(4, A_READ);
        [self.b[6], self.b[7]] = [self.i[4], self.i[5]];
        self.point(6, A_WRITE);
        [self.l[6], self.l[7]] = [self.rd(A_LENGTH), self.rd(A_LENGTH + 1)];
        self.m[5] = 128;
        let [a, b] = self.input;
        for (k, x) in [(6usize, [a[0], b[0]]), (7, [a[1], b[1]])] {
            let at = self.post(k, self.m[2]);
            self.put(at, x);
        }
        self.wr2_w(A_WRITE, [self.i[6], self.i[7]]);
        self.i[6] = self.wrapped(6, -3i32 as u32);
        self.i[7] = self.wrapped(7, -3i32 as u32);
        for k in [4usize, 5] {
            let at = self.post(k, self.m[5]);
            let w = self.ld_w(at);
            let at = self.post(k, self.m[0]);
            self.wr2_w(at, w);
        }
    }

    /// Steps 929 to 962: the mixed pairs plus the feedback into the two lines of delay B.
    pub(super) fn delay_write_b(&mut self) {
        [self.l[6], self.l[7]] = [self.rd(OUT_LENGTH), self.rd(OUT_LENGTH + 1)];
        self.point(0, B_STATE);
        self.point(4, B_READ);
        [self.b[6], self.b[7]] = [self.i[4], self.i[5]];
        self.point(6, B_WRITE);
        [self.l[6], self.l[7]] = [self.rd(B_LENGTH), self.rd(B_LENGTH + 1)];
        self.m[5] = 256;
        self.m[6] = 258;
        let (a, b) = (self.at(MIXED[0]), self.at(MIXED[0] + 2));
        let fed = [0, 1, 2, 3].each(|k| self.at(FEEDBACK + 2 * k));
        let left = [a[0], b[0]];
        let right = [a[1], b[1]];
        let y = [
            add(left, fed[0]),
            add(left, fed[1]),
            add(right, fed[2]),
            add(right, fed[3]),
        ];
        self.put(self.i[6].wrapping_add(self.m[6]), y[2]);
        self.put(self.i[7].wrapping_add(self.m[6]), y[3]);
        for (k, v) in [(6usize, y[0]), (7, y[1])] {
            let at = self.post(k, self.m[2]);
            self.put(at, v);
        }
        self.wr2_w(B_WRITE, [self.i[6], self.i[7]]);
        self.i[6] = self.wrapped(6, -3i32 as u32);
        self.i[7] = self.wrapped(7, -3i32 as u32);
        for k in [4usize, 5] {
            let at = self.post(k, self.m[5]);
            let w = self.ld_w(at);
            let at = self.post(k, self.m[2]);
            self.wr2_w(at, w);
            let at = self.post(k, self.m[5]);
            let w = self.ld_w(at);
            self.wr2_w(self.i[k].wrapping_add(self.m[0]), w);
        }
    }

    /// Steps 1209 to 1292: the four tap outputs weighted into each side's two output pairs and
    /// two feedback pairs.
    pub(super) fn mix(&mut self) {
        for side in 0..2u32 {
            let i1 = self.i[1];
            let mut sum: [Pair<F>; 4] = [[F::from_word(0); 2]; 4];
            for k in 0..4u32 {
                let at = TAPS + 8 * k + 4 * side;
                let p = [self.at(at), self.at(at + 2)];
                let g = self.cast(i1.wrapping_add(2 * k).wrapping_sub(22));
                let h = self.cast(i1.wrapping_add(2 * k).wrapping_sub(21));
                let term = [mul(p[0], g), mul(p[1], g), mul(p[0], h), mul(p[1], h)];
                sum = if k == 0 {
                    term
                } else {
                    [0, 1, 2, 3].each(|n| add(sum[n], term[n]))
                };
            }
            let at = MIXED[side as usize];
            self.put(at, sum[0]);
            self.put(at + 2, sum[1]);
            let at = FEEDBACK + 4 * side;
            self.put(at, [sum[2][0], sum[3][0]]);
            self.put(at + 2, [sum[2][1], sum[3][1]]);
        }
    }

    /// Steps 1293 to 1412: the two output filter stages over each side, on the same states.
    pub(super) fn output_filters(&mut self) -> Kept<F> {
        self.output_side(0);
        self.output_side(2)
    }

    /// Both stages for the side whose pairs are at `MIXED[0] + side` and `MIXED[1] + side`.
    #[inline(always)]
    fn output_side(&mut self, side: u32) -> Kept<F> {
        let x = [self.at(MIXED[0] + side), self.at(MIXED[1] + side)];
        let (y, _) = self.output_stage(x, 32, 16, 32);
        let (y, kept) = self.output_stage(y, 27, 20, 28);
        self.put(MIXED[0] + side, y[0]);
        self.put(MIXED[1] + side, y[1]);
        kept
    }

    /// One filter stage for the two pairs: coefficients from `I1 - c`, states at `I0 + s`
    /// (`+ 8` for the second pair), dry / wet words at `I0 - w`.
    #[inline(always)]
    fn output_stage(&mut self, x: [Pair<F>; 2], c: u32, s: u32, w: u32) -> ([Pair<F>; 2], Kept<F>) {
        let (i0, i1) = (self.i[0], self.i[1]);
        let k: [Pair<F>; 5] =
            [0, 1, 2, 3, 4].each(|o| self.cast(i1.wrapping_add(o).wrapping_sub(c)));
        let row = |o: u32| i0.wrapping_add(s + o);
        let y = [0, 1].each(|n| add(mul(x[n], k[0]), self.at(row(8 * n as u32))));
        let second = [self.at(row(2)), self.at(row(10))];
        let feedback = [mul(k[3], y[0]), mul(k[3], y[1])];
        let first = [0, 1].each(|n| sub(add(second[n], mul(x[n], k[1])), feedback[n]));
        let next = [0, 1].each(|n| sub(mul(x[n], k[2]), mul(k[4], y[n])));
        self.put(row(0), first[0]);
        self.put(row(8), first[1]);
        let mix = [0u32, 2].each(|o| self.ld_w(i0.wrapping_add(o).wrapping_sub(w)));
        self.put(row(2), next[0]);
        self.put(row(10), next[1]);
        let out = [0, 1].each(|n| {
            let m = pair(mix[n]);
            add(sub(y[n], mul(m, y[n])), mul(m, x[n]))
        });
        let kept = Kept {
            x,
            dry: [0, 1].each(|n| mul(pair(mix[n]), x[n])),
            feedback,
            mix,
        };
        (out, kept)
    }

    /// Steps 1413 to 1440: the filtered sides join the bank sums; the four pairs go out, and the
    /// data registers get the values the routine leaves in them.
    pub(super) fn output(&mut self, kept: Kept<F>) {
        let [a, b] = MIXED;
        let dry = [a, a + 2, b, b + 2].each(|at| self.at(at));
        let gain = self.cast(self.i[1].wrapping_sub(14));
        let scaled = dry.each(|x| mul(x, gain));
        let mut sum = [0, 1, 2, 3].each(|n| add(self.at(0xB4850 + 2 * n as u32), scaled[n]));
        let volume = self.ld_w(self.i[0].wrapping_add(36));
        let level = pair(volume);
        sum[0] = mul(sum[0], level);
        sum[1] = mul(sum[1], level);
        self.i[0] = self.rd(SAVED_I0);
        self.i[4] = self.rd(self.i[1].wrapping_sub(5));
        for (k, v) in [(0usize, sum[0]), (0, sum[1]), (4, sum[2]), (4, sum[3])] {
            let at = self.post(k, self.m[2]);
            self.put(at, v);
        }
        [self.l[6], self.l[7]] = [self.rd(OUT_LENGTH), self.rd(OUT_LENGTH + 1)];

        let float = |p: Pair<F>| [V::F(p[0]), V::F(p[1])];
        let word = |w: [u32; 2]| [V::W(w[0]), V::W(w[1])];
        for n in 0..4 {
            self.rg[n] = float(sum[n]);
            self.rg[4 + n] = float(scaled[n]);
        }
        self.rg[8] = word(volume);
        self.rg[9] = float(kept.x[1]);
        self.rg[10] = float(kept.dry[0]);
        self.rg[11] = float(kept.dry[1]);
        self.rg[12] = float(kept.feedback[0]);
        self.rg[13] = float(kept.feedback[1]);
        self.rg[14] = word(kept.mix[0]);
        self.rg[15] = word(kept.mix[1]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pointer_pair_comes_from_two_words() {
        let mut c = Core::<f32>::blank(&[(10, 2)]);
        c.wr(10, 7);
        c.wr(11, 9);
        c.point(6, 10);
        assert_eq!((c.i[6], c.i[7]), (7, 9));
    }
}
