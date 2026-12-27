//! The rotor section of the Leslie processor, `0x1256AD..=0x12592C` (its first 300 steps),
//! written as equations: rotor phases, the 65 point rotor table lookups and the modulation words
//! they give.
//!
//! Every value is a pair (one per SIMD element of the DSP). The stages keep the firmware's order
//! of float operations and leave the registers, pointers, flags and memory as the steps do.
//! VERIFIED: the recorded state of the tagged port after every call (`tests_fw_leslie_native.rs`,
//! `tests_fw_leslie_eq.rs`).
//!
//! No allocation.
//!
//! Check: `every_ring_and_drive_word_stays_as_recorded`, `forty_bit_states_stay_as_recorded`,
//! `random_rotor_words_stay_as_recorded`.

use super::fw_ext40::Fp;
use super::fw_leslie_core::{dag_next, Core, V};
use super::fw_leslie_eq_cabinet::{add, mul, words, Each, Pair};
use super::fw_leslie_eq_main::{float31, ONE};
use super::fw_leslie_ops::{deposit, extract, to_int_word};

/// Rotor phase words and the clamp of the fast rotor (firmware addresses, `0xB2F21..0xB2F28`).
const PHASE_LIMIT: u32 = 0xB2F21;
const PHASE: u32 = 0xB2F23;
const PHASE_STEP: u32 = 0xB2F25;
const PHASE_GATE: u32 = 0xB2F1F;
const PHASE_OFFSET: u32 = 0xB2F27;
const PHASE_B: u32 = 0xB4CB2;
/// Output pointer of the first rotor, saved `I0` of the caller, and the two rotor tables.
const OUT_A: u32 = 0xB2FCA;
const SAVED_I0: u32 = 0xB4CCC;
const TABLE_A: u32 = 0xB4E97;
const TABLE_B: u32 = 0xB4CD0;
/// Distance between two rotor tables, in words.
const TABLE_LEN: u32 = 65;
/// Interpolation fractions of the rotor A taps: `[g, -1 - g]` pairs per group.
const FRACTIONS_A: u32 = 0xB4864;
/// The float -1.0.
const MINUS_ONE: u32 = 0xBF80_0000;
/// Smoothing coefficient of the depth word (`f14`).
const SMOOTH: u32 = 0x3F7D_A3C2;
/// `r15`: the `FLOAT ... BY` scale, 2^-31.
const SCALE: u32 = 0xFFFF_FFE1;

fn iadd(a: [u32; 2], b: [u32; 2]) -> [u32; 2] {
    [a[0].wrapping_add(b[0]), a[1].wrapping_add(b[1])]
}

/// Table position of the two elements and their interpolation weights.
#[derive(Clone, Copy)]
struct Taps<F> {
    /// `m3`, `m4`: table index of element x and element y.
    index: [u32; 2],
    /// Weights `[1 - frac, frac]` of element x (`r5`) and of element y (`r6`).
    x: Pair<F>,
    y: Pair<F>,
}

impl<F: Fp> Taps<F> {
    /// Phase word: bits 31..26 index the table, bits 25..0 are the fraction.
    fn new(phase: [u32; 2]) -> Self {
        let frac: Pair<F> = [0, 1].each(|c| float31(deposit(phase[c], 5, 26)));
        let one = F::from_word(ONE);
        let rest = [one.sub(frac[0]), one.sub(frac[1])];
        Taps {
            index: phase.each(|p| extract(p, 26, 6, false)),
            x: [rest[0], frac[0]],
            y: [rest[1], frac[1]],
        }
    }
}

/// Integer parts, fractions and complements of a delay in samples.
struct Delay<F> {
    whole: [u32; 2],
    /// `[g_x, -1 - g_x]` and `[g_y, -1 - g_y]` with `g` the (not positive) fraction.
    x: Pair<F>,
    y: Pair<F>,
}

/// Splits the negated delay `v` (`f4 = -1 * value`) with truncation toward zero.
#[inline(always)]
fn split<F: Fp>(v: Pair<F>) -> Delay<F> {
    let minus = F::from_word(MINUS_ONE);
    let whole = [0, 1].each(|c| to_int_word(v[c].to_f64().trunc()));
    let g: Pair<F> = [0, 1].each(|c| v[c].sub(F::from_f64(f64::from(whole[c] as i32))));
    let h = [minus.sub(g[0]), minus.sub(g[1])];
    Delay {
        whole,
        x: [g[0], h[0]],
        y: [g[1], h[1]],
    }
}

impl<F: Fp> Core<F> {
    /// Linear interpolation of both elements in the table at `base`.
    #[inline(always)]
    fn lookup(&self, base: u32, t: &Taps<F>) -> Pair<F> {
        let a = mul(self.at(base.wrapping_add(t.index[0])), t.x);
        let b = mul(self.at(base.wrapping_add(t.index[1])), t.y);
        [a[0].add(a[1]), b[0].add(b[1])]
    }

    #[inline(always)]
    fn next_table(&self, base: u32) -> u32 {
        dag_next(base, TABLE_LEN, self.l[6], self.b[6])
    }

    /// The delay of the table at `base`.
    #[inline(always)]
    fn delay(&self, base: u32, t: &Taps<F>) -> Delay<F> {
        let minus = F::from_word(MINUS_ONE);
        let v = self.lookup(base, t);
        split([minus.mul(v[0]), minus.mul(v[1])])
    }

    /// Rotor phases: advances the accumulator and returns the phases of the two rotors.
    fn rotor_phases(&mut self) -> ([u32; 2], [u32; 2]) {
        let sum = iadd(self.ld_w(PHASE), self.ld_w(PHASE_STEP));
        let limit = self.ld_w(PHASE_LIMIT);
        let gate = self.ld_w(PHASE_GATE);
        // past the limit (negative `limit - sum`) the limit is taken, unless the gate is zero
        let next = [0, 1].each(|c| {
            let over = limit[c].wrapping_sub(sum[c]) & 0x8000_0000 != 0;
            if gate[c] != 0 && over {
                limit[c]
            } else {
                sum[c]
            }
        });
        let second = iadd(self.ld_w(PHASE_OFFSET), next);
        self.wr2_w(PHASE, next);
        // the registers exchange their elements: the second rotor gets the y word of the first
        let b = [next[1], second[1]];
        self.wr2_w(PHASE_B, b);
        ([next[0], second[0]], b)
    }

    /// Four groups of four rotor A tables: one delay and three taps each.
    fn rotor_a(&mut self, t: &Taps<F>) -> u32 {
        let mut table = TABLE_A;
        for group in 0..4u32 {
            let out = OUT_A.wrapping_add(16 * group).wrapping_sub(32);
            let d = self.delay(table, t);
            self.wr2_w(out, d.whole);
            self.wr2_w(FRACTIONS_A + 4 * group, words(d.x));
            self.wr2_w(FRACTIONS_A + 4 * group + 2, words(d.y));
            for k in [10u32, 12, 14] {
                table = self.next_table(table);
                let v = self.lookup(table, t);
                self.wr2_w(out.wrapping_add(k), words(v));
            }
            if group < 3 {
                table = self.next_table(table);
            }
        }
        table
    }

    /// The three rotor B delays; returns the table they end on.
    fn rotor_b(&mut self, t: &Taps<F>) -> u32 {
        let mut table = TABLE_B;
        for k in 0..3u32 {
            if k > 0 {
                table = self.next_table(table);
            }
            let d = self.delay(table, t);
            self.wr2_w(0xB4CB6 + 2 * k, d.whole);
            self.wr2_w(0xB4CBE + 4 * k, words(d.x));
            self.wr2_w(0xB4CC0 + 4 * k, words(d.y));
        }
        table
    }

    /// Smooths the depth word and returns the two weight pairs `(s, 1 - s)` it gives.
    fn depth(&mut self, out: u32) -> [(Pair<F>, Pair<F>); 2] {
        let target = self.at(out.wrapping_add(38));
        let state = self.at(out.wrapping_add(40));
        let coef = F::from_word(SMOOTH);
        let s: Pair<F> = [0, 1].each(|c| state[c].sub(target[c]).mul(coef).add(target[c]));
        self.wr2_w(out.wrapping_add(40), words(s));
        let one = F::from_word(ONE);
        [0, 1].each(|c| {
            let v = [s[c]; 2];
            (v, [one.sub(s[c]); 2])
        })
    }

    /// The first 300 steps of the processor.
    #[allow(clippy::too_many_lines)]
    pub(super) fn rotor(&mut self) {
        self.wr2_w(SAVED_I0, [self.i[0]; 2]);
        let (phase_a, phase_b) = self.rotor_phases();
        self.rotor_a(&Taps::new(phase_a));
        let (i0, i1) = (self.rd(0xB4CB4), self.rd(0xB4CB5));
        let t = Taps::new(phase_b);
        let mut table = self.rotor_b(&t);
        let [(s0, c0), (s1, c1)] = self.depth(i0);

        // two passes: two neighbouring tables, cross-faded by both depth weights
        for offset in [32u32, 28] {
            table = self.next_table(table);
            let v = self.lookup(table, &t);
            table = self.next_table(table);
            let w = self.lookup(table, &t);
            let out = i0.wrapping_sub(offset);
            self.wr2_w(out, words(add(mul(c0, v), mul(s0, w))));
            self.wr2_w(out.wrapping_add(2), words(add(mul(c1, v), mul(s1, w))));
        }

        // the speed counter and the last delay
        let count = iadd(
            self.ld_w(i0.wrapping_add(32)),
            [self.rd(i1.wrapping_sub(13)); 2],
        );
        let total = iadd(count, self.ld_w(i0.wrapping_add(34)));
        self.wr2_w(i0.wrapping_add(32), count);
        let level: Pair<F> = total.each(|w| F::from_f64(float31::<F>(w).to_f64().abs()));
        let gain = F::from_word(self.rd(i1.wrapping_sub(11)));
        let bias_word = self.rd(i1.wrapping_sub(12));
        let bias = F::from_word(bias_word);
        let minus = F::from_word(MINUS_ONE);
        let d = split(level.each(|l| minus.mul(gain.mul(l).add(bias))));
        let k3 = F::from_word(self.rd(i1.wrapping_sub(7)));
        let k9 = F::from_word(self.rd(i1.wrapping_sub(9)));
        let k4 = F::from_word(self.rd(i1.wrapping_sub(6)));
        self.wr2_w(0xB4CBC, d.whole);
        let r12 = k9.mul(k4);
        let r3 = k3.mul(k4);
        let r8 = k9.sub(r12).add(r3);
        self.wr2_w(i0.wrapping_sub(24), words(d.x));
        self.wr2_w(i0.wrapping_sub(22), words(d.y));
        self.wr2_w(i1.wrapping_sub(9), words([r8; 2]));

        // pointers and coefficient of the next section
        let (next_i0, next_i1) = (self.rd(0xB4CCE), self.rd(0xB4CCF));
        let i2 = self.rd(SAVED_I0);
        let i4 = self.rd(next_i1.wrapping_add(17));
        let r4 = self.ld_w(0xB2F3C);

        self.i[0] = next_i0;
        self.i[1] = next_i1;
        self.i[2] = i2;
        self.i[4] = i4;
        self.i[6] = table;
        self.m[3] = t.index[0];
        self.m[4] = t.index[1];
        self.an = total.each(|w| w & 0x8000_0000 != 0);
        self.az = total.each(|w| w == 0);

        let word = |w: [u32; 2]| [V::W(w[0]), V::W(w[1])];
        let float = |p: Pair<F>| [V::F(p[0]), V::F(p[1])];
        self.rg[0] = word(d.whole);
        self.rg[1] = word(total);
        self.rg[2] = word([bias_word; 2]);
        self.rg[3] = float([r3; 2]);
        self.rg[4] = word(r4);
        self.rg[5] = float(t.x);
        self.rg[6] = float(t.y);
        self.rg[7] = word([MINUS_ONE; 2]);
        self.rg[8] = float([r8; 2]);
        self.rg[9] = float(d.x);
        self.rg[10] = float(d.y);
        self.rg[11] = float(c0);
        self.rg[12] = float([r12; 2]);
        self.rg[13] = float(s0);
        self.rg[14] = float(s1);
        self.rg[15] = word([SCALE; 2]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taps_split_a_phase_into_index_and_weights() {
        let t = Taps::<f32>::new([3 << 26 | 1 << 25, 64u32.wrapping_shl(26)]);
        assert_eq!(t.index, [3, 0]);
        assert_eq!(t.x, [0.5, 0.5]);
        assert_eq!(t.y, [1.0, 0.0]);
    }

    #[test]
    fn a_delay_truncates_toward_zero_and_keeps_the_complement() {
        let d = split::<f32>([-2.25, -7.0]);
        assert_eq!(d.whole, [-2i32 as u32, -7i32 as u32]);
        assert_eq!(d.x, [-0.25, -0.75]);
        assert_eq!(d.y, [0.0, -1.0]);
    }
}
