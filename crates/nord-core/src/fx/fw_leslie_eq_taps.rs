//! The rotor taps of the Leslie processor and their filters: the four taps of rotor A with a
//! filter bank each (`0x125B0D..=0x125E8E`, steps 529 to 928) and the four taps of rotor B, the
//! first three through a shelf with a clipped state (`0x125EDC..=0x126110`, steps 963 to 1208).
//!
//! Each tap reads two delay lines for two channels, two words per element, weighted by the
//! fraction pairs the rotor section computed.
//! VERIFIED: the recorded state of the tagged port after every call (`tests_fw_leslie_native.rs`,
//! `tests_fw_leslie_eq.rs`).
//!
//! No allocation.
//!
//! Check: `every_ring_and_drive_word_stays_as_recorded`, `forty_bit_states_stay_as_recorded`,
//! `random_rotor_words_stay_as_recorded`.

use super::fw_ext40::Fp;
use super::fw_leslie_core::Core;
use super::fw_leslie_eq_cabinet::{add, mul, sub, Each, Pair};
use super::fw_leslie_eq_main::clip;

/// Delay pointer words of the taps (`M4`, `M5`) and their fraction pairs.
const A_POINTERS: u32 = 0xB2FAA;
const A_FRACTIONS: u32 = 0xB4864;
const B_POINTERS: u32 = 0xB4CB6;
const B_FRACTIONS: u32 = 0xB4CBE;
/// The fixed fractions of the fourth tap of rotor B.
const B_FIXED: u32 = 0xB2F4C;
/// The second channel of a tap, held in memory while the first is filtered.
const HELD: u32 = 0xB485E;
/// The bank sums and the eight tap outputs.
const SUMS: u32 = 0xB4850;
pub(super) const TAPS: u32 = 0xB4C8A;

/// The four pairs of a tap: `[first delay line pair, second]`, each with two words.
type Tap<F> = [[Pair<F>; 2]; 2];

impl<F: Fp> Core<F> {
    /// One element per delay line: the words at `p` (and `q`) dotted with the fraction pair.
    #[inline(always)]
    fn dots(&self, p: u32, q: u32, c: [Pair<F>; 2]) -> Pair<F> {
        let a = mul(c[0], self.at(p));
        let b = mul(c[1], self.at(q));
        [a[0].add(a[1]), b[0].add(b[1])]
    }

    /// The two words of the tap at `(I4, I5)`.
    #[inline(always)]
    fn words_at(&self, c: [Pair<F>; 2]) -> [Pair<F>; 2] {
        let (p, q) = (self.i[4], self.i[5]);
        [0, 1].each(|k| {
            let step = self.m[k];
            self.dots(p.wrapping_add(step), q.wrapping_add(step), c)
        })
    }

    /// Steps 529 to 928: the four rotor A taps, each through the filter bank of its rows; the
    /// bank outputs are summed into `SUMS`.
    pub(super) fn rotor_a_taps(&mut self) {
        for k in 0..4u32 {
            let src = A_POINTERS + 16 * k;
            [self.m[4], self.m[5]] = [self.rd(src), self.rd(src + 1)];
            self.i[4] = self.wrapped(6, self.m[4]);
            self.i[5] = self.wrapped(6, self.m[5]);
            let c = [0, 2].each(|o| self.at(A_FRACTIONS + 4 * k + o));
            let left = self.words_at(c);
            self.i[4] = self.wrapped(7, self.m[4]);
            self.i[5] = self.wrapped(7, self.m[5]);
            let right = self.words_at(c);
            self.put(HELD, left[1]);
            self.put(HELD + 2, right[1]);

            let rows = self.i[0].wrapping_add(16 * k).wrapping_sub(30);
            for n in 0..2u32 {
                let x = if n == 0 {
                    [left[0], right[0]]
                } else {
                    [self.at(HELD), self.at(HELD + 2)]
                };
                let mut y = self.bank(rows, x);
                if k > 0 {
                    y = [
                        add(y[0], self.at(SUMS + 2 * n)),
                        add(y[1], self.at(SUMS + 2 * n + 4)),
                    ];
                }
                if k == 3 {
                    let gain = self.cast(self.i[1].wrapping_sub(28));
                    y = [mul(y[0], gain), mul(y[1], gain)];
                }
                self.put(SUMS + 2 * n, y[0]);
                self.put(SUMS + 2 * n + 4, y[1]);
            }
        }
    }

    /// The filter bank of one tap on the rows at `o`: two state pairs per channel and the three
    /// band gains.
    #[inline(always)]
    fn bank(&mut self, o: u32, x: [Pair<F>; 2]) -> [Pair<F>; 2] {
        let row = |k: u32| o.wrapping_add(k);
        let g = self.cast(self.i[1].wrapping_sub(32));
        let h = self.cast(self.i[1].wrapping_sub(30));
        let low = [self.at(row(0)), self.at(row(4))];
        let mid = [0, 1].each(|c| add(self.at(row(2 + 4 * c as u32)), mul(low[c], g)));
        let damp = [mul(low[0], h), mul(low[1], h)];
        let d = self.at(row(8));
        let high = [0, 1].each(|c| sub(sub(x[c], mid[c]), damp[c]));
        self.put(row(2), mid[0]);
        self.put(row(6), mid[1]);
        let e = self.at(row(10));
        let new_low = [0, 1].each(|c| add(mul(high[c], g), low[c]));
        let f = self.at(row(12));
        self.put(row(0), new_low[0]);
        self.put(row(4), new_low[1]);
        [0, 1].each(|c| {
            let direct = add(mul(x[c], d), mul(mid[c], e));
            let top = sub(high[c], mul(h, new_low[c]));
            add(direct, mul(top, f))
        })
    }

    /// Steps 963 to 1208: the four rotor B taps; their outputs go to `TAPS`.
    pub(super) fn rotor_b_taps(&mut self) {
        for k in 0..4u32 {
            let src = B_POINTERS + 2 * k;
            [self.m[4], self.m[5]] = [self.rd(src), self.rd(src + 1)];
            self.i[2] = self.wrapped(6, self.m[4]);
            self.i[3] = self.wrapped(7, self.m[5]);
            let at = if k < 3 { B_FRACTIONS + 4 * k } else { B_FIXED };
            let c = [self.at(at), self.at(at + 2)];
            let mut tap: Tap<F> = [[[F::from_word(0); 2]; 2]; 2];
            for (n, out) in tap[0].iter_mut().enumerate() {
                let step = self.m[n];
                *out = self.dots(
                    self.i[2].wrapping_add(step),
                    self.i[3].wrapping_add(step),
                    c,
                );
            }
            self.i[4] = self.wrapped(2, self.m[6]);
            self.i[5] = self.wrapped(3, self.m[6]);
            tap[1] = self.words_at(c);

            let out = TAPS + 8 * k;
            // channel `n` pairs the two elements of word `n` of both halves of the tap
            for n in 0..2u32 {
                let mut y = [tap[0][n as usize], tap[1][n as usize]];
                if k < 3 {
                    y = self.shelf(k, y);
                }
                self.put(out + 2 * n, y[0]);
                self.put(out + 2 * n + 4, y[1]);
            }
        }
    }

    /// The shelf of rotor B tap `k`: a state pair per channel, held within the limit.
    #[inline(always)]
    fn shelf(&mut self, k: u32, x: [Pair<F>; 2]) -> [Pair<F>; 2] {
        let i0 = self.i[0];
        let row = |o: u32| i0.wrapping_add(8 * k + o).wrapping_sub(20);
        let g = self.at(i0.wrapping_add(4 + 2 * k));
        let a = self.at(i0.wrapping_add(10 + 2 * k));
        let state = [self.at(row(0)), self.at(row(4))];
        let mid = [0, 1].each(|c| add(self.at(row(2 + 4 * c as u32)), mul(state[c], g)));
        let high = [0, 1].each(|c| sub(sub(x[c], mid[c]), mul(state[c], a)));
        self.put(row(2), mid[0]);
        self.put(row(6), mid[1]);
        let limit = self.cast(self.i[1].wrapping_sub(10));
        let next = [0, 1].each(|c| {
            let v = add(mul(high[c], g), state[c]);
            [clip(v[0], limit[0]), clip(v[1], limit[1])]
        });
        self.put(row(0), next[0]);
        self.put(row(4), next[1]);
        [0, 1].each(|c| sub(add(mid[c], high[c]), mul(a, next[c])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tap_dots_each_delay_line_with_its_own_fraction_pair() {
        let mut c = Core::<f32>::blank(&[(0x100, 8)]);
        for (k, v) in [1.0f32, 2.0, 3.0, 4.0].into_iter().enumerate() {
            c.wr(0x100 + k as u32, v.to_bits());
        }
        assert_eq!(
            c.dots(0x100, 0x102, [[10.0, 1.0], [1.0, 10.0]]),
            [12.0, 43.0]
        );
    }
}
