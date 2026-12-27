//! Stage 4 of the cabinet equations (`fw_leslie_eq_cabinet.rs`): the section cascade with the
//! output gain, and the registers, pointers and flags the routine leaves behind.
//!
//! VERIFIED: as the parent module (`tests_fw_leslie_eq.rs`).
//!
//! Allocation free.
//!
//! Check: `the_cabinet_stays_as_recorded`, `it_stays_as_recorded_for_other_tap_and_section_counts`.

use super::fw_ext40::Fp;
use super::fw_leslie_core::{Core, V};
use super::fw_leslie_eq_cabinet::{add, both, mul, pair, sub, words, Context, FirEnd, Pair};

/// VERIFIED: the output scale `128`, the word the routine loads at `0x123903`
/// (`tests_fw_leslie_eq.rs`).
///
/// Check: `the_cabinet_stays_as_recorded`, `it_stays_as_recorded_for_other_tap_and_section_counts`.
const OUTPUT_SCALE: u32 = 0x4300_0000;

/// What the last stage leaves in the registers.
pub(super) struct CascadeEnd<F: Fp> {
    history: u32,
    state: u32,
    coefficient: u32,
    out_value: Pair<F>,
    state_pointer_word: u32,
    last_c4: u32,
    last_c5: u32,
    y8: Pair<F>,
    y9: Pair<F>,
    work_word: [u32; 2],
    t11: Pair<F>,
    r12: Pair<F>,
    r13: Pair<F>,
    work_end: u32,
    out_end: u32,
    sections: u32,
}

impl<F: Fp> Core<F> {
    /// Stage 4: per frame, the section cascade on a history pair and the output gain.
    pub(super) fn cabinet_cascade(&mut self, c: &Context) -> CascadeEnd<F> {
        const BACK2: u32 = 0xffff_fffe;
        const BACK3: u32 = 0xffff_fffd;
        const BACK6: u32 = 0xffff_fffa;
        let zero: Pair<F> = both(0);
        let h = c.history.step(self.rd(c.at(-10)), self.rd(c.at(-5)));
        let h = c.history.step(h, self.rd(c.at(-2)));
        let mut end = CascadeEnd {
            history: h,
            state: 0,
            coefficient: 0,
            out_value: zero,
            state_pointer_word: 0,
            last_c4: 0,
            last_c5: 0,
            y8: zero,
            y9: zero,
            work_word: [0; 2],
            t11: zero,
            r12: zero,
            r13: zero,
            work_end: c.work(),
            out_end: c.io,
            sections: 0,
        };
        for _ in 0..2 {
            let x = pair::<F>(self.ld_w(end.history));
            end.history = c.history.step(end.history, 2);
            let mut k = self.rd(c.at(-32));
            end.state_pointer_word = self.rd(c.at(-31));
            let mut q = end.state_pointer_word;
            // sections between the first and the last (`st - 29`, less one)
            end.sections = self.rd(c.at(-29)).wrapping_sub(1);
            // the next coefficient word (both lanes), and the next state pair
            macro_rules! coef {
                ($raw:ident, $step:expr) => {{
                    end.$raw = self.rd(k);
                    k = k.wrapping_add($step);
                    both::<F>(end.$raw)
                }};
            }
            macro_rules! state {
                ($step:expr) => {{
                    let v = self.ld_w(q);
                    q = q.wrapping_add($step);
                    pair::<F>(v)
                }};
            }
            macro_rules! store {
                ($value:expr, $step:expr) => {{
                    self.wr2_w(q, words($value));
                    q = q.wrapping_add($step);
                }};
            }

            // first section
            let k4 = coef!(last_c4, 1);
            let mut y8 = mul(x, k4);
            let mut r12 = state!(4);
            let k4 = coef!(last_c4, 1);
            let next8 = mul(x, k4);
            let mut y1 = add(y8, r12);
            y8 = next8;
            let k4 = coef!(last_c4, 4);
            r12 = mul(y1, k4);
            let k5 = coef!(last_c5, BACK3);
            let mut y9 = mul(y1, k5);
            let k4 = coef!(last_c4, 4);
            let mut r13 = state!(BACK2);
            let next8 = mul(x, k4);
            let mut t10 = sub(y8, r12);
            y8 = next8;
            let k5 = coef!(last_c5, BACK3);
            let next9 = mul(y1, k5);
            let mut x0 = add(y9, r13);
            let mut k4 = coef!(last_c4, 4);
            r12 = state!(BACK2);
            y9 = next9;
            let mut t11;

            // the sections between: two per pass, all but one fed by the one before
            for _ in 0..end.sections.min(64) {
                let product = mul(y1, k4);
                t10 = add(t10, r12);
                let k5 = coef!(last_c5, 4);
                r12 = product;
                r13 = mul(x0, k5);
                k4 = coef!(last_c4, BACK3);
                store!(t10, 8);
                let next8 = mul(x0, k4);
                t10 = sub(y8, r12);
                y8 = next8;
                let k5 = coef!(last_c5, 4);
                r12 = state!(BACK6);
                let next9 = mul(y1, k5);
                t11 = sub(y9, r13);
                y9 = next9;
                k4 = coef!(last_c4, BACK3);
                store!(t10, 4);
                let next8 = mul(x0, k4);
                y1 = add(y8, r12);
                y8 = next8;
                let k5 = coef!(last_c5, 4);
                r13 = state!(BACK2);
                let product = mul(x0, k5);
                t11 = add(t11, r13);
                r13 = product;
                k4 = coef!(last_c4, 4);
                r12 = mul(y1, k4);
                let k5 = coef!(last_c5, BACK3);
                store!(t11, 8);
                let next9 = mul(y1, k5);
                t11 = sub(y9, r13);
                y9 = next9;
                k4 = coef!(last_c4, 4);
                r13 = state!(BACK6);
                let next8 = mul(x0, k4);
                t10 = sub(y8, r12);
                y8 = next8;
                let k5 = coef!(last_c5, BACK3);
                store!(t11, 4);
                let next9 = mul(y1, k5);
                x0 = add(y9, r13);
                y9 = next9;
                k4 = coef!(last_c4, 4);
                r12 = state!(BACK2);
            }

            // last section
            let product = mul(y1, k4);
            t10 = add(t10, r12);
            let k5 = coef!(last_c5, 1);
            r12 = product;
            r13 = mul(x0, k5);
            store!(t10, 2);
            t10 = sub(y8, r12);
            let k5 = coef!(last_c5, 1);
            let next9 = mul(y1, k5);
            t11 = sub(y9, r13);
            y9 = next9;
            store!(t10, 4);
            let k5 = coef!(last_c5, 0);
            r13 = state!(BACK2);
            let product = mul(x0, k5);
            t11 = add(t11, r13);
            r13 = product;
            store!(t11, 2);
            t11 = sub(y9, r13);
            store!(t11, 0);

            let gain = both::<F>(self.rd(c.at(-30)));
            let shaped = mul(x0, gain);
            end.work_word = self.ld_w(end.work_end);
            end.work_end = end.work_end.wrapping_add(2);
            let out = mul(add(shaped, pair(end.work_word)), both(OUTPUT_SCALE));
            self.wr2_w(end.out_end, words(out));
            end.out_end = end.out_end.wrapping_add(2);

            end.state = q;
            end.coefficient = k;
            end.out_value = out;
            (end.y8, end.y9, end.t11, end.r12, end.r13) = (y8, y9, t11, r12, r13);
        }
        end
    }

    /// The registers, pointers and flags as the routine leaves them.
    pub(super) fn cabinet_registers(
        &mut self,
        c: &Context,
        fir: &FirEnd,
        ring: u32,
        end: &CascadeEnd<F>,
    ) {
        let w = |x: u32| [V::W(x); 2];
        let f = |x: Pair<F>| [V::F(x[0]), V::F(x[1])];
        self.rg[0] = f(end.out_value);
        self.rg[1] = w(OUTPUT_SCALE);
        self.rg[2] = w(end.state_pointer_word);
        self.rg[3] = w(end.sections);
        self.rg[4] = w(end.last_c4);
        self.rg[5] = w(end.last_c5);
        self.rg[8] = f(end.y8);
        self.rg[9] = f(end.y9);
        self.rg[10] = [V::W(end.work_word[0]), V::W(end.work_word[1])];
        self.rg[11] = f(end.t11);
        self.rg[12] = f(end.r12);
        self.rg[13] = f(end.r13);
        self.i[0] = end.out_end;
        self.i[1] = c.st;
        self.i[2] = end.work_end;
        self.i[5] = ring;
        self.i[6] = c.st;
        self.i[7] = end.history;
        self.i[8] = end.state;
        self.i[9] = fir.taps_pointer;
        self.b[5] = self.rd(c.at(-20));
        self.b[7] = c.history.base;
        self.l[5] = 0;
        self.l[7] = 0;
        self.m[3] = self.rd(c.at(-5));
        for (n, v) in [(4, 4), (5, -3), (11, 4), (12, -6), (13, 8), (14, -2)] {
            self.m[n] = v as u32;
        }
        self.an = [(end.sections as i32) < 0; 2];
        self.az = [end.sections == 0; 2];
        self.tf = [false; 2];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cascade_writes_the_output_block_and_advances_two_frames() {
        let mut c = Core::<f32>::new();
        c.call([0.1, 0.0, 0.1, 0.0]);
        let (st, io) = (c.rd(0xB2F2A), 0xB4850);
        (c.i[0], c.i[1]) = (io, st);
        let context = c.cabinet_context().expect("the boot context");
        let end = c.cabinet_cascade(&context);
        assert_eq!((end.out_end, end.work_end), (io + 4, st - 14));
        assert_eq!(
            c.ld_w(io + 2),
            [end.out_value[0].to_bits(), end.out_value[1].to_bits()]
        );
    }
}
