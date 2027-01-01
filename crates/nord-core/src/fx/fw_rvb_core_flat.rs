//! The reverb core `0x123F61` of types 0 and 1 as a flat kernel.
//!
//! The same arithmetic and the same memory accesses, in the same order, as the generated port
//! (`fw_rvb_steps.rs`, now the test reference), with every register a local of a fixed type (a
//! float pair or a word pair) in place of the tagged register file, and the two-lane operations
//! of [`super::fw_ext40::FpPair`]. No allocation.
//!
//! VERIFIED: `tests` compare every memory word and both output frames with the generated port;
//! the oracle checks are `tests_fw_rvb_golden.rs`.
//!
//! Check: `the_flat_core_leaves_every_word_of_the_generated_core`.

use super::{dag_next, Core, CTX};
use crate::fx::fw_ext40::Fp;

#[inline(always)]
fn float<F: Fp>(w: [u32; 2]) -> [F; 2] {
    [F::from_word(w[0]), F::from_word(w[1])]
}

#[inline(always)]
fn words<F: Fp>(x: [F; 2]) -> [u32; 2] {
    [x[0].to_word(), x[1].to_word()]
}

/// Exchanges the upper lane of `a` with the lower lane of `b`.
#[inline(always)]
fn cross<T: Copy>(a: &mut [T; 2], b: &mut [T; 2]) {
    std::mem::swap(&mut a[1], &mut b[0]);
}

/// Whether this CPU runs the wide builds of the reverb kernels. The portable x86-64 build is
/// SSE2 without BMI; the same Rust source compiled for AVX2 and BMI2 spends fewer instructions on
/// the 40-bit format. Rust never fuses a multiply with an add, so both builds give the same bits
/// (tests beside each kernel). One cached load after the first call, no allocation.
#[cfg(target_arch = "x86_64")]
#[inline]
pub(in crate::fx) fn wide_available() -> bool {
    std::arch::is_x86_feature_detected!("avx2")
        && std::arch::is_x86_feature_detected!("bmi1")
        && std::arch::is_x86_feature_detected!("bmi2")
        && std::arch::is_x86_feature_detected!("lzcnt")
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt")]
unsafe fn run_wide<F: Fp>(core: &mut Core<F>, f0: [u32; 2], f2: [u32; 2]) -> [[F; 2]; 2] {
    core.run_portable(f0, f2)
}

impl<F: Fp> Core<F> {
    #[inline(always)]
    fn pair(&self, a: u32) -> [u32; 2] {
        let at = a as usize;
        match self.mem.get(at..at + 2) {
            Some(s) => [s[0], s[1]],
            None => [self.rd(a), self.rd(a.wrapping_add(1))],
        }
    }

    #[inline(always)]
    fn fpair(&self, a: u32) -> [F; 2] {
        float(self.pair(a))
    }

    /// The word at `a` as a float in both lanes (a broadcast load).
    #[inline(always)]
    fn both(&self, a: u32) -> [F; 2] {
        [F::from_word(self.rd(a)); 2]
    }

    #[inline(always)]
    fn put(&mut self, a: u32, w: [u32; 2]) {
        let at = a as usize;
        match self.mem.get_mut(at..at + 2) {
            Some(s) => s.copy_from_slice(&w),
            None => {
                self.wr(a, w[0]);
                self.wr(a.wrapping_add(1), w[1]);
            }
        }
    }

    #[inline(always)]
    fn fput(&mut self, a: u32, x: [F; 2]) {
        self.put(a, words(x));
    }

    /// One call of the core on frames 0 and 2 of the low-passed block; returns the two frames of
    /// `R12`, `R14` as words.
    pub(super) fn run_flat(&mut self, f0: [u32; 2], f2: [u32; 2]) -> [[u32; 2]; 2] {
        self.run_regs(f0, f2).map(words)
    }

    /// [`Core::run_flat`] with `R12`, `R14` as the registers hold them: 40 bits on [`Fp`] formats
    /// that keep them.
    pub(in crate::fx) fn run_regs(&mut self, f0: [u32; 2], f2: [u32; 2]) -> [[F; 2]; 2] {
        #[cfg(target_arch = "x86_64")]
        if wide_available() {
            // SAFETY: the CPU reports every feature `run_wide` is compiled for.
            return unsafe { run_wide(self, f0, f2) };
        }
        self.run_portable(f0, f2)
    }

    #[inline(always)]
    fn run_portable(&mut self, f0: [u32; 2], f2: [u32; 2]) -> [[F; 2]; 2] {
        let c = |k: i32| CTX.wrapping_add(k as u32);
        let (add, sub, mul) = (F::add2, F::sub2, F::mul2);

        // The smoothed amount.
        let g = self.both(c(17));
        let s = mul(self.fpair(c(20)), g);
        let t = self.fpair(c(18));
        let s = add(s, sub(t, mul(t, g)));
        self.fput(c(20), s);

        let mut i6 = self.rd(c(-13));
        let mut i7 = self.rd(c(-13));

        // Input line: average the two channels and write them behind the predelay.
        let b2 = self.rd(c(39));
        let l2 = self.rd(c(40));
        let m4 = self.rd(c(43));
        let mut i2 = self.rd(c(41));
        let (x, y) = (float::<F>(f0), float::<F>(f2));
        let mut a = [x[0].avg(x[1]), x[1].avg(x[0])];
        let mut b = [y[0].avg(y[1]), y[1].avg(y[0])];
        cross(&mut a, &mut b);
        let i4 = dag_next(i2, m4, l2, b2);
        let fb = mul(self.fpair(c(-28)), self.both(c(-11)));
        let tap = self.pair(i4);
        let a = add(a, fb);
        self.fput(i2, a);
        i2 = dag_next(i2, 2, l2, b2);
        self.put(c(41), [i2; 2]);

        let r0: [F; 2] = float([tap[0], self.rd(c(-26))]);
        let r1: [F; 2] = float([tap[1], self.rd(c(-22))]);
        let r2 = self.fpair(c(-32));
        let r3 = self.fpair(c(-30));
        let (g2, g4) = (self.fpair(c(2)), self.fpair(c(4)));
        let (g12, g13) = (self.both(c(12)), self.both(c(13)));

        // Six early sums of two taps each, per lane pair.
        let line = |core: &mut Self, i6: &mut u32| {
            let v = core.fpair(*i6);
            *i6 = i6.wrapping_add(2);
            v
        };
        let d12 = line(self, &mut i6);
        let t8 = mul(r0, g2);
        let d14 = line(self, &mut i6);
        let t10 = mul(r2, g12);
        let g6 = self.fpair(c(6));
        let t9 = mul(r0, g4);
        let g14 = self.both(c(14));
        let t11 = mul(r2, g13);
        let g8 = self.fpair(c(8));
        let u8_ = mul(r0, g6);
        let r0 = add(t8, d12);
        let g15 = self.both(c(15));
        let u10 = mul(r2, g14);
        let r2 = add(t10, d14);
        let g10 = self.fpair(c(10));
        let t12 = mul(r0, g8);
        let g16 = self.both(c(16));
        let t14 = mul(r2, g15);
        let d13 = line(self, &mut i6);
        let t9 = add(t9, t12);
        let d15 = line(self, &mut i6);
        let t11 = add(t11, t14);
        let g2 = self.fpair(c(2));
        let t13 = mul(r0, g10);
        let t12 = add(t9, d13);
        let g12 = self.both(c(12));
        let t15 = mul(r2, g16);
        let t14 = add(t11, d15);
        let g4 = self.fpair(c(4));
        let v8 = mul(r1, g2);
        let t13 = add(u8_, t13);
        let g13 = self.both(c(13));
        let v10 = mul(r3, g12);
        let t15 = add(u10, t15);
        let g6 = self.fpair(c(6));
        let v9 = mul(r1, g4);
        let g14 = self.both(c(14));
        let v11 = mul(r3, g13);
        let g8 = self.fpair(c(8));
        let w8 = mul(r1, g6);
        let r1 = add(v8, t12);
        let g15 = self.both(c(15));
        let w10 = mul(r3, g14);
        let r3 = add(v10, t14);
        let g10 = self.fpair(c(10));
        let v12 = mul(r1, g8);
        let g16 = self.both(c(16));
        let v14 = mul(r3, g15);
        let v9 = add(v9, v12);
        self.fput(c(-32), r2);
        let v11 = add(v11, v14);
        self.fput(c(-30), r3);
        let k = self.both(c(-17));
        let v13 = mul(r1, g10);
        let t12 = add(v9, t13);
        let q = self.both(c(-15));
        let v15 = mul(r3, g16);
        let t14 = add(v11, t15);
        let t6 = add(w8, v13);
        self.fput(i7, t12);
        i7 = i7.wrapping_add(2);
        let t7 = add(w10, v15);
        self.fput(i7, t14);
        i7 = i7.wrapping_add(2);

        // The first pass through the tank lines, ahead of the loop.
        let h2 = self.pair(c(-25));
        let h3 = self.pair(c(-21));
        let r2 = float::<F>(h2);
        let r3 = float::<F>(h3);
        let d12 = line(self, &mut i6);
        let t8 = mul(r0, k);
        let d14 = line(self, &mut i6);
        let t10 = mul(r2, k);
        self.fput(c(-26), r0);
        let u8_ = mul(r0, q);
        let r0 = add(t8, d12);
        self.put(c(-22), h2);
        let u10 = mul(r2, q);
        let r2 = add(t10, d14);
        let d13 = line(self, &mut i6);
        let t12 = mul(r0, q);
        let d15 = line(self, &mut i6);
        let t14 = mul(r2, q);
        let t13 = mul(r0, k);
        let t8 = add(u8_, d13);
        self.fput(i7, t6);
        i7 = i7.wrapping_add(2);
        let t15 = mul(r2, k);
        let t10 = add(u10, d15);
        self.fput(i7, t7);
        i7 = i7.wrapping_add(2);
        self.fput(c(-24), r1);
        let u8_ = mul(r1, k);
        let t12 = sub(t8, t12);
        self.put(c(-20), h3);
        let u10 = mul(r3, k);
        let t14 = sub(t10, t14);
        let d9 = self.fpair(c(-26));
        let w8 = mul(r1, q);
        let r1 = add(u8_, t12);
        let d11 = self.fpair(c(-22));
        let w10 = mul(r3, q);
        let r3 = add(u10, t14);
        let t12 = mul(r1, q);
        let t13 = sub(d9, t13);
        let passes = self.rd(c(-18)).min(64);
        let t14 = mul(r3, q);
        let t15 = sub(d11, t15);
        let d9 = self.fpair(c(-24));
        let v13 = mul(r1, k);
        let t8 = add(w8, t13);
        let d11 = self.fpair(c(-20));
        let v15 = mul(r3, k);
        let t10 = add(w10, t15);

        let [mut r0, mut r1, mut r2, mut r3] = [r0, r1, r2, r3];
        let [mut r8, mut r10, mut r12, mut r14] = [t8, t10, t12, t14];
        let [mut r9, mut r11, mut r13, mut r15] = [d9, d11, v13, v15];
        for _ in 0..passes {
            let d12 = line(self, &mut i6);
            let p8 = mul(r0, k);
            let r6 = sub(r8, r12);
            let d14 = line(self, &mut i6);
            let p10 = mul(r2, k);
            let r7 = sub(r10, r14);
            self.fput(c(-26), r0);
            let u8_ = mul(r0, q);
            r0 = add(p8, d12);
            self.fput(c(-22), r2);
            let u10 = mul(r2, q);
            r2 = add(p10, d14);
            let d13 = line(self, &mut i6);
            r12 = mul(r0, q);
            r9 = sub(r9, r13);
            let d15 = line(self, &mut i6);
            r14 = mul(r2, q);
            r11 = sub(r11, r15);
            self.fput(i7.wrapping_add(4), r9);
            r13 = mul(r0, k);
            r8 = add(u8_, d13);
            self.fput(i7.wrapping_add(6), r11);
            r15 = mul(r2, k);
            r10 = add(u10, d15);
            self.fput(c(-24), r1);
            let p8 = mul(r1, k);
            r12 = sub(r8, r12);
            self.fput(c(-20), r3);
            let p10 = mul(r3, k);
            r14 = sub(r10, r14);
            let d9 = self.fpair(c(-26));
            let u8_ = mul(r1, q);
            r1 = add(p8, r12);
            let d11 = self.fpair(c(-22));
            let u10 = mul(r3, q);
            r3 = add(p10, r14);
            let next9 = self.fpair(c(-24));
            r12 = mul(r1, q);
            r13 = sub(d9, r13);
            let next11 = self.fpair(c(-20));
            r14 = mul(r3, q);
            r15 = sub(d11, r15);
            r9 = next9;
            r11 = next11;
            // The routine also reloads `R6`, `R7` from a table here; both are replaced before they
            // are read again, so that load is left out.
            self.fput(i7, r6);
            r8 = add(u8_, r13);
            r13 = mul(r1, k);
            i7 = i7.wrapping_add(2);
            self.fput(i7, r7);
            r10 = add(u10, r15);
            r15 = mul(r3, k);
            i7 = i7.wrapping_add(6);
        }

        let r12 = sub(r8, r12);
        let r14 = sub(r10, r14);
        let r13 = sub(r9, r13);
        self.fput(i7, r12);
        i7 = i7.wrapping_add(2);
        let r15 = sub(r11, r15);
        self.fput(i7, r14);
        i7 = i7.wrapping_add(2);
        self.fput(i7, r13);
        i7 = i7.wrapping_add(2);
        self.fput(i7, r15);
        self.fput(c(-26), r0);
        self.fput(c(-22), r1);
        self.fput(c(-24), r2);
        self.fput(c(-20), r3);
        self.fput(c(-28), [r2[1], r3[1]]);

        // Damping into the diffuser input.
        let b2 = self.rd(c(44));
        let l2 = self.rd(c(45));
        let mut i2 = self.rd(c(46));
        let m4 = self.rd(c(48));
        let p = self.both(c(-1));
        let h6 = self.fpair(c(-5));
        let i4 = dag_next(i2, m4, l2, b2);
        let h7 = self.fpair(c(-3));
        let h6 = mul(h6, p);
        let h7 = mul(h7, p);
        let (r4, r5) = ([r2[1]; 2], [r3[1]; 2]);
        self.fput(c(-10), r4);
        let r4 = add(r4, h6);
        self.fput(c(-8), r5);
        let first = self.pair(i4);
        let r5 = add(r5, h7);
        self.fput(i2, r4);
        i2 = dag_next(i2, 2, l2, b2);
        let second = self.pair(i4.wrapping_add(2));
        self.fput(i2, r5);
        i2 = dag_next(i2, 2, l2, b2);
        self.put(c(46), [i2; 2]);

        // Four all-pass diffusers in series.
        let mut x = float::<F>([first[0], second[0]]);
        let mut z = float::<F>([first[1], second[1]]);
        let b6 = self.rd(c(50));
        let l6 = self.rd(c(32));
        let m6 = l6;
        let i6 = self.rd(c(52));
        let (k5, k6) = (self.both(c(38)), self.both(c(37)));
        let at = |core: &Self, o: i32| {
            let m = core.pair(c(o));
            (dag_next(i6, m[0], l6, b6), dag_next(i6, m[1], l6, b6))
        };
        let mut write = (i6, i6.wrapping_add(m6));
        for o in [24, 26, 28, 30] {
            let (p, q) = at(self, o);
            let d1 = self.fpair(p);
            let d9 = self.fpair(q.wrapping_add(m6));
            let t2 = mul(k5, x);
            let t10 = mul(k5, z);
            let t1 = add(t2, d1);
            let t9 = add(t10, d9);
            let t2 = mul(k6, t1);
            let t10 = mul(k6, t9);
            let out = add(t2, x);
            let out_z = add(t10, z);
            x = t1;
            z = t9;
            self.fput(write.0, out);
            self.fput(write.1, out_z);
            write = (p, q.wrapping_add(m6));
        }
        let i6 = dag_next(i6, 2, l6, b6);
        self.put(c(52), [i6; 2]);

        // Output filter and the dry/wet words.
        cross(&mut x, &mut z);
        let p = self.both(c(-6));
        let h3 = self.fpair(c(-10));
        let h4 = self.fpair(c(-8));
        let h3 = mul(h3, p);
        let k0 = self.both(c(0));
        let h4 = mul(h4, p);
        let h6 = self.fpair(c(22));
        let t10 = mul(x, k0);
        let k1 = self.both(c(1));
        let t11 = mul(z, k0);
        let t12 = mul([t10[1], t10[0]], k1);
        let g = self.both(c(20));
        let t13 = mul([t11[1], t11[0]], k1);
        let out_gain = mul(g, h6);
        let t10 = add(t10, t12);
        self.fput(c(-5), x);
        let t11 = add(t11, t13);
        self.fput(c(-3), z);
        let t13 = add(t10, h3);
        let e12 = self.fpair(c(-32));
        let t15 = add(t11, h4);
        let e14 = self.fpair(c(-30));
        let y12 = mul(e12, out_gain);
        self.fput(c(-32), t13);
        let y14 = mul(e14, out_gain);
        self.fput(c(-30), t15);
        [y12, y14]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fx::fw_ext40::E40;

    /// Frames with levels spread over many binades, signed zeros and silence.
    fn input(call: u32, seed: &mut u32) -> [[f32; 2]; 2] {
        std::array::from_fn(|_| {
            [0, 1].map(|ch| {
                *seed ^= *seed << 13;
                *seed ^= *seed >> 17;
                *seed ^= *seed << 5;
                let level = [1.0, 0.3, 1e-9, 1e-20, 0.0, -0.0, 4.0][(call / 53 + ch) as usize % 7];
                (*seed as i32 as f32) * 2e-10 * level
            })
        })
    }

    fn same_as_generated<F: Fp>(calls: u32) {
        for rvb_type in 0..2 {
            for colour in 0..3 {
                let mut flat = Core::<F>::new(rvb_type);
                let mut port = Core::<F>::new(rvb_type);
                flat.set_colour(rvb_type, colour);
                port.set_colour(rvb_type, colour);
                // A send and a dry that are both heard, not yet settled.
                for core in [&mut flat, &mut port] {
                    core.set_ctx(0x12, 0.3f32.to_bits());
                    core.set_ctx(0x13, 0.7f32.to_bits());
                }
                let mut seed = 0x1234_5677 + rvb_type as u32;
                let mut heard = false;
                for call in 0..calls {
                    let [a, b] = input(call, &mut seed);
                    let y = flat.call(a, b);
                    let want = port.call_generated(a, b);
                    let bits =
                        |x: ([f32; 2], [f32; 2])| (x.0.map(f32::to_bits), x.1.map(f32::to_bits));
                    assert_eq!(
                        bits(y),
                        bits(want),
                        "type {rvb_type} colour {colour} call {call}"
                    );
                    heard |= y.0[0] != 0.0;
                    if call % 89 == 0 || call + 1 == calls {
                        let at = flat
                            .mem
                            .iter()
                            .zip(port.mem.iter())
                            .position(|(x, y)| x != y);
                        assert_eq!(at, None, "type {rvb_type} colour {colour} call {call}");
                    }
                }
                assert!(heard, "type {rvb_type} colour {colour}: silent");
            }
        }
    }

    #[test]
    fn the_flat_core_leaves_every_word_of_the_generated_core() {
        same_as_generated::<E40>(8_000);
        same_as_generated::<f32>(2_000);
    }

    #[test]
    fn the_portable_build_gives_the_dispatched_bits() {
        for rvb_type in 0..2 {
            let mut wide = Core::<E40>::new(rvb_type);
            let mut portable = Core::<E40>::new(rvb_type);
            for core in [&mut wide, &mut portable] {
                core.set_colour(rvb_type, 1);
                core.set_ctx(0x12, 0.3f32.to_bits());
                core.set_ctx(0x13, 0.7f32.to_bits());
            }
            let mut seed = 0x0BAD_5EED;
            for call in 0..4_000 {
                let x = input(call, &mut seed).map(|f| f.map(f32::to_bits));
                let a = wide.run_flat(x[0], x[1]);
                let b = portable.run_portable(x[0], x[1]).map(words);
                assert_eq!(a, b, "type {rvb_type} call {call}");
            }
            assert!(wide.mem == portable.mem, "type {rvb_type}");
        }
    }
}
