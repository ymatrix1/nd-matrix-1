//! The packed multi-tap reverb core `0x120D8A` as a flat kernel.
//!
//! The same arithmetic and the same memory accesses, in the same order, as the generated port
//! (`fw_rvbm_steps_core.rs`, now the test reference), with every register a local of a fixed type
//! (a float pair or a word pair) in place of the tagged register file, and the two-lane
//! operations of [`super::fw_ext40::FpPair`]. No allocation.
//!
//! VERIFIED: `tests` compare every memory word and both output pairs with the generated port;
//! the oracle checks are `tests_fw_rvbm_golden.rs`.
//!
//! Check: `e40_port_reproduces_the_oracle_fingerprints`.

use crate::fx::fw_ext40::Fp;
use crate::fx::fw_leslie_core::{dag_next, dag_next_signed, Core, V};
use crate::fx::fw_leslie_ops::to_int_word;
use crate::fx::fw_short_float::{fpack, funpack};

/// A memory window of the reverb: `(base, length, index in mem)`.
type Window = (u32, u32, u32);

#[inline(always)]
fn float<F: Fp>(w: [u32; 2]) -> [F; 2] {
    [F::from_word(w[0]), F::from_word(w[1])]
}

#[inline(always)]
fn words<F: Fp>(x: [F; 2]) -> [u32; 2] {
    [x[0].to_word(), x[1].to_word()]
}

/// `FPACK` of both lanes of one register and of a second one deposited in the upper half, on the
/// register words (a loaded word is packed as it is, not through the float format).
#[inline(always)]
fn pack2(lo: [u32; 2], hi: [u32; 2]) -> [u32; 2] {
    [
        fpack(lo[0]) | ((fpack(hi[0]) & 0xFFFF) << 16),
        fpack(lo[1]) | ((fpack(hi[1]) & 0xFFFF) << 16),
    ]
}

/// The two packed short floats of a pair of words as single words: the low halves, then the high
/// halves.
#[inline(always)]
fn unpack_words(w: [u32; 2]) -> ([u32; 2], [u32; 2]) {
    (
        [funpack(w[0]), funpack(w[1])],
        [funpack(w[0] >> 16), funpack(w[1] >> 16)],
    )
}

/// [`unpack_words`] read as floats.
#[inline(always)]
fn unpack2<F: Fp>(w: [u32; 2]) -> ([F; 2], [F; 2]) {
    let (lo, hi) = unpack_words(w);
    (float(lo), float(hi))
}

impl<F: Fp> Core<F> {
    /// The pair at `a`, expected in window `w`; any other address takes the general path.
    #[inline(always)]
    fn pair_in(&self, w: Window, a: u32) -> [u32; 2] {
        let d = a.wrapping_sub(w.0);
        if d < w.1 - 1 {
            let at = (w.2 + d) as usize;
            [self.mem[at], self.mem[at + 1]]
        } else {
            let p = self.ld(a);
            [p[0].wd(), p[1].wd()]
        }
    }

    /// Stores the pair `v` at `a`, expected in window `w`.
    #[inline(always)]
    fn put_in(&mut self, w: Window, a: u32, v: [u32; 2]) {
        let d = a.wrapping_sub(w.0);
        if d < w.1 - 1 {
            let at = (w.2 + d) as usize;
            self.mem[at] = v[0];
            self.mem[at + 1] = v[1];
        } else {
            self.wr2(a, [V::W(v[0]), V::W(v[1])]);
        }
    }

    /// The word at `a`, expected in window `w`.
    #[inline(always)]
    fn word_in(&self, w: Window, a: u32) -> u32 {
        let d = a.wrapping_sub(w.0);
        if d < w.1 {
            self.mem[(w.2 + d) as usize]
        } else {
            self.rd(a)
        }
    }

    /// One call of the core: `r12`, `r14` are frames 0 and 2 of the filtered block as words, the
    /// context is at `I1` and `M9` steps the tap tables. Returns the two output pairs as registers
    /// (a store keeps [`Fp::to_word`] of them).
    #[inline(always)]
    pub(in crate::fx) fn rvbm_core_flat(&mut self, r12: [u32; 2], r14: [u32; 2]) -> [[F; 2]; 2] {
        // The windows in the order `ReverbMulti::new` lays them out.
        // The tap tables `I4` and `I1` point into the row, `I10` and `I11` into the PM block.
        let (row, pm) = (self.win[0], self.win[2]);
        let (ring, line) = (self.win[3], self.win[4]);
        let signed = self.signed_bounds;
        let step = |i: u32, m: u32, l: u32, b: u32| {
            if signed {
                dag_next_signed(i, m, l, b)
            } else {
                dag_next(i, m, l, b)
            }
        };
        let m9 = self.m[9];
        let ctx = self.i[1];
        let c = |k: i32| ctx.wrapping_add(k as u32);

        // Smoothed amount.
        let p = [F::from_word(self.word_in(row, c(-32))); 2];
        let s = F::mul2(float(self.pair_in(row, c(-29))), p);
        let t = float::<F>(self.pair_in(row, c(-31)));
        let s = F::add2(s, F::sub2(t, F::mul2(t, p)));
        self.put_in(row, c(-29), words(s));

        // Bank toggle: the tap tables of this call.
        let table = self.pair_in(row, c(0));
        let bank = self.word_in(row, c(-2)) ^ 1;
        let table = if bank != 0 {
            self.pair_in(row, c(1))
        } else {
            table
        };
        self.put_in(row, c(-2), [bank; 2]);
        let i4 = table[0];
        let t4 = |k: i32| i4.wrapping_add(k as u32);

        // The SDRAM line: `B2`, `L2`, `I2`.
        let b2 = self.word_in(row, c(-15));
        let l2 = self.word_in(row, c(-14));
        let mut i2 = self.word_in(row, c(-13));
        let mut m5 = self.word_in(row, t4(-30));
        let mut m3 = self.word_in(row, t4(-29));
        i2 = step(i2, m5, l2, b2);
        self.put_in(row, c(-13), [i2; 2]);
        i2 = step(i2, m3, l2, b2);
        let mut i10 = self.word_in(row, t4(-28));
        // `M = [I10, 1]`: the next step length of the tap table.
        macro_rules! next10 {
            () => {{
                let v = self.word_in(pm, i10);
                i10 = i10.wrapping_add(m9);
                v
            }};
        }

        // Input filters.
        let p = [F::from_word(self.word_in(row, c(-27))); 2];
        let z = float::<F>(self.pair_in(row, c(-26)));
        let r1 = F::add2(F::mul2(float(r12), p), F::sub2(z, F::mul2(z, p)));
        let r0 = F::add2(F::mul2(float(r14), p), F::sub2(r1, F::mul2(r1, p)));
        self.put_in(row, c(-26), words(r0));
        let (mut r0, mut r1) = if self.word_in(row, c(-2)) != 0 {
            ([r0[1], r0[0]], [r1[1], r1[0]])
        } else {
            (r0, r1)
        };
        m3 = next10!();
        let mut m4 = next10!();
        std::mem::swap(&mut r0[1], &mut r1[0]);
        let held = self.pair_in(row, c(2));
        self.put_in(row, c(2), words(r1));
        self.put_in(line, i2, pack2(words(r0), held));
        i2 = step(i2, m3, l2, b2);
        let w = self.pair_in(line, i2);
        i2 = step(i2, m4, l2, b2);
        let (r0, r2) = unpack2::<F>(w);

        // The DM ring: `B6`, `L6`, `I6` and the four all-pass sections.
        let b6 = self.word_in(row, c(-24));
        let l6 = self.word_in(row, c(-23));
        let mut i6 = self.word_in(row, c(-22));
        let m6 = self.word_in(row, t4(-32));
        m3 = self.word_in(row, t4(-31));
        let mut i11 = self.word_in(row, c(-20));
        i6 = step(i6, m6, l6, b6);
        self.put_in(row, c(-22), [i6; 2]);
        i6 = step(i6, m3, l6, b6);
        macro_rules! next11 {
            () => {{
                let v = self.word_in(pm, i11);
                i11 = i11.wrapping_add(m9);
                v
            }};
        }
        m5 = next11!();
        m3 = next11!();
        m4 = next11!();

        let mut g = [F::from_word(self.word_in(row, c(-19))); 2];
        i6 = step(i6, m5, l6, b6);
        let mut r1 = float::<F>(self.pair_in(ring, i6));
        i6 = step(i6, 2, l6, b6);
        let mut r12 = F::mul2(r1, g);
        let mut r3 = float::<F>(self.pair_in(ring, i6));
        i6 = step(i6, m3, l6, b6);
        let mut r14 = F::mul2(r3, g);
        let mut r0 = F::add2(r0, r12);
        m3 = next11!();
        let mut r2 = F::add2(r2, r14);
        self.put_in(ring, i6, words(r0));
        i6 = step(i6, 2, l6, b6);
        for gain in [-18i32, -17, -16] {
            r12 = F::mul2(r0, g);
            self.put_in(ring, i6, words(r2));
            i6 = step(i6, m4, l6, b6);
            r14 = F::mul2(r2, g);
            m4 = next11!();
            r0 = F::sub2(r1, r12);
            g = [F::from_word(self.word_in(row, c(gain))); 2];
            r2 = F::sub2(r3, r14);
            r1 = float(self.pair_in(ring, i6));
            i6 = step(i6, 2, l6, b6);
            r12 = F::mul2(r1, g);
            r3 = float(self.pair_in(ring, i6));
            i6 = step(i6, m3, l6, b6);
            r14 = F::mul2(r3, g);
            r0 = F::add2(r0, r12);
            // The last section reads no further step length before the block ends.
            if gain != -16 {
                m3 = next11!();
            }
            r2 = F::add2(r2, r14);
            self.put_in(ring, i6, words(r0));
            i6 = step(i6, 2, l6, b6);
        }
        r12 = F::mul2(r0, g);
        self.put_in(ring, i6, words(r2));
        i6 = step(i6, m4, l6, b6);
        r14 = F::mul2(r2, g);
        let r0 = F::sub2(r1, r12);
        let r2 = F::sub2(r3, r14);

        // Modulation: advance the two phases and split them into offset and fraction.
        m4 = next10!();
        let inc = self.pair_in(row, t4(-27));
        let phase = self.pair_in(row, t4(-26));
        let mid = [0, 1].map(|k| phase[k].wrapping_add(inc[k]));
        let depth = self.pair_in(row, t4(-24));
        let next = [0, 1].map(|k| mid[k].wrapping_add(inc[k]));
        self.put_in(row, t4(-26), next);
        let scale = 2f64.powi(-31);
        let tri = |v: u32| {
            let x = F::from_f64(f64::from(v as i32) * scale);
            F::from_f64(x.to_f64().abs())
        };
        let pos = F::mul2([tri(next[0]), tri(mid[0])], float([depth[0]; 2]));
        let whole = [
            to_int_word(pos[0].to_f64().trunc()),
            to_int_word(pos[1].to_f64().trunc()),
        ];
        let back = |v: u32| F::from_f64(f64::from(v as i32));
        let frac = F::sub2(pos, [back(whole[0]), back(whole[1])]);
        self.put_in(row, t4(-21), words(frac));
        self.put_in(row, t4(-23), [whole[0], whole[1].wrapping_sub(whole[0])]);

        let w = self.pair_in(line, i2);
        i2 = step(i2, m4, l2, b2);
        let (r1, r3) = unpack2::<F>(w);
        m3 = next10!();
        let p = [F::from_word(self.word_in(row, c(-11))); 2];
        let r0 = F::add2(r0, F::mul2(r1, p));
        let r2 = F::add2(r2, F::mul2(r3, p));
        let w = self.pair_in(line, i2);
        i2 = step(i2, m3, l2, b2);
        // These two go back to the ring as they are: a `-0.0` keeps its sign.
        let (r1, r3) = unpack_words(w);
        let i5 = self.word_in(row, c(-24));
        m5 = self.word_in(row, c(-23));
        m3 = self.word_in(row, t4(-23));
        m4 = self.word_in(row, t4(-22));
        self.put_in(ring, i6, r1);
        i6 = step(i6, 2, l6, b6);
        self.put_in(ring, i6, r3);
        i6 = step(i6, 0xFFFF_FFFE, l6, b6);
        // The guard words behind the ring.
        let head = self.pair_in(ring, i5);
        self.put_in(ring, i5.wrapping_add(m5), head);

        // Interpolated modulated taps.
        let frac = self.pair_in(row, t4(-21));
        let (fa, fb) = (float::<F>([frac[0]; 2]), float::<F>([frac[1]; 2]));
        i6 = step(i6, m3, l6, b6);
        let a0 = float::<F>(self.pair_in(ring, i6));
        i6 = step(i6, 1, l6, b6);
        let a1 = float::<F>(self.pair_in(ring, i6));
        i6 = step(i6, 1, l6, b6);
        i6 = step(i6, m4, l6, b6);
        let b0 = float::<F>(self.pair_in(ring, i6));
        i6 = step(i6, 1, l6, b6);
        let d1 = F::sub2(a1, a0);
        let b1 = float::<F>(self.pair_in(ring, i6));
        let d3 = F::sub2(b1, b0);
        let r1 = F::add2(a0, F::mul2(d1, fa));
        let r3 = F::add2(b0, F::mul2(d3, fb));

        let p = [F::from_word(self.word_in(row, c(-10))); 2];
        let r0 = F::add2(r0, F::mul2(r1, p));
        let r2 = F::add2(r2, F::mul2(r3, p));
        let r1 = F::sub2(r1, F::mul2(r0, p));
        m3 = next10!();
        let r3 = F::sub2(r3, F::mul2(r2, p));
        m4 = next10!();
        m5 = next10!();
        self.put_in(line, i2, pack2(words(r0), words(r2)));
        i2 = step(i2, m3, l2, b2);
        m3 = next10!();
        self.put_in(line, i2, pack2(words(r1), words(r3)));
        i2 = step(i2, m4, l2, b2);
        let w = self.pair_in(line, i2);
        i2 = step(i2, m5, l2, b2);
        let (r1, r3) = unpack2::<F>(w);
        let w = self.pair_in(line, i2);
        i2 = step(i2, m3, l2, b2);
        let (r0, r2) = unpack2::<F>(w);

        // The second all-pass pair.
        let p = [F::from_word(self.word_in(row, c(-9))); 2];
        let r1 = F::add2(r1, F::mul2(r0, p));
        let r3 = F::add2(r3, F::mul2(r2, p));
        let r0 = F::sub2(r0, F::mul2(r1, p));
        m3 = next10!();
        let r2 = F::sub2(r2, F::mul2(r3, p));
        self.put_in(line, i2, pack2(words(r1), words(r3)));
        i2 = step(i2, m3, l2, b2);

        // Damping filter across the four lines.
        let p = [F::from_word(self.word_in(row, c(-8))); 2];
        let q = [F::from_word(self.word_in(row, c(-7))); 2];
        let z = float::<F>(self.pair_in(row, t4(-19)));
        let one = |x: [F; 2], z: [F; 2]| F::add2(F::mul2(x, p), F::mul2(z, q));
        let y3 = one([r2[1], r2[0]], z);
        let y2 = one(r2, y3);
        let y1 = one([r0[1], r0[0]], y2);
        let y0 = one(r0, y1);
        m3 = next10!();
        self.put_in(row, t4(-19), words(y0));
        let (mut r0, mut r1, mut r2, mut r3) = (y0, y1, y2, y3);
        std::mem::swap(&mut r0[1], &mut r1[0]);
        std::mem::swap(&mut r2[1], &mut r3[0]);
        m4 = next10!();
        self.put_in(line, i2, pack2(words(r0), words(r2)));
        i2 = step(i2, m3, l2, b2);

        // Seven output taps.
        let mut i1 = self.word_in(row, t4(-17));
        let mut sum = float::<F>([0; 2]);
        let mut sum2 = sum;
        let mut w = self.pair_in(line, i2);
        i2 = step(i2, m4, l2, b2);
        for _ in 0..7 {
            let (lo, hi) = unpack2::<F>(w);
            m4 = next10!();
            let p = [F::from_word(self.word_in(row, i1)); 2];
            i1 = i1.wrapping_add(1);
            sum = F::add2(sum, F::mul2(lo, p));
            sum2 = F::add2(sum2, F::mul2(hi, p));
            w = self.pair_in(line, i2);
            i2 = step(i2, m4, l2, b2);
        }

        // Output pairs.
        let held = self.pair_in(row, c(4));
        self.put_in(row, c(4), words(sum));
        let mut out11 = float::<F>(held);
        let mut out10 = sum2;
        std::mem::swap(&mut out11[0], &mut out10[1]);
        if self.word_in(row, c(-2)) != 0 {
            out10 = [out10[1], out10[0]];
            out11 = [out11[1], out11[0]];
        }
        let p = [F::from_word(self.word_in(row, c(-29))); 2];
        [F::mul2(out11, p), F::mul2(out10, p)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fx::fw_ext40::E40;
    use crate::fx::fw_rvbm::ReverbMulti;

    /// Runs the flat core of `a` and the generated core of `b` on the same machine state.
    fn same_core<F: Fp>(signed: bool, calls: u32) {
        for rvb_type in ReverbMulti::<F>::TYPES {
            let mut a = ReverbMulti::<F>::new(rvb_type).unwrap();
            a.never_skip();
            a.set_signed_bounds(signed);
            let mut b = a.clone();
            let mut seed = 0x9E37_79B9u32 ^ rvb_type as u32;
            for call in 0..calls {
                let x: [[u32; 2]; 2] = std::array::from_fn(|_| {
                    [0, 1].map(|_| {
                        seed ^= seed << 13;
                        seed ^= seed >> 17;
                        seed ^= seed << 5;
                        ((seed as i32 as f32) * 2e-10).to_bits()
                    })
                });
                let y = a.core.rvbm_core_flat(x[0], x[1]).map(words);
                b.core.rg[12] = [V::W(x[0][0]), V::W(x[0][1])];
                b.core.rg[14] = [V::W(x[1][0]), V::W(x[1][1])];
                b.core.rvbm_core();
                let want = [12, 14].map(|r| [b.core.rg[r][0].wd(), b.core.rg[r][1].wd()]);
                assert_eq!(y, want, "type {rvb_type} call {call}");
                if call % 97 == 0 || call + 1 == calls {
                    let at = a
                        .core
                        .mem
                        .iter()
                        .zip(b.core.mem.iter())
                        .position(|(x, y)| x != y);
                    assert_eq!(at, None, "type {rvb_type} call {call}");
                }
                assert_eq!(
                    a.core.stray(),
                    b.core.stray(),
                    "type {rvb_type} call {call}"
                );
            }
        }
    }

    #[test]
    fn the_flat_core_leaves_every_word_of_the_generated_core() {
        same_core::<E40>(false, 12_000);
        same_core::<f32>(false, 2_000);
    }

    #[test]
    fn the_flat_core_follows_the_signed_bounds_rule() {
        same_core::<E40>(true, 12_000);
    }
}
