//! The firmware's 40 bit float on `f64` registers, bit exact.
//!
//! A register holds the `f64` image of a 40 bit value: the sign, the exponent rebiased by 896
//! (zero and 255 become the `f64` zero / Inf exponents, so no bit is lost) and the 31 bit
//! fraction in the top of the `f64` fraction. An operation runs on the host FPU and the result is
//! rounded to the 32 bit significand. Rounding twice (53 then 32 bits) differs from rounding
//! once only when the first rounding lands on a midpoint of the 32 bit grid, so a midpoint, a
//! result outside the 40 bit range, an Inf, a NaN or a `-0` sum goes to the integer routines of
//! [`super::f40`], which decide. Exponent zero words are `f64` denormals, so the thread's flush
//! mode changes what the host returns for them; the result here does not depend on it.
//!
//! VERIFIED: `operations_equal_the_integer_routines` (random, special and midpoint operands)
//! and the interpreter comparisons of `native::tests`, `native::tests_b3` and
//! `farfisa_fw::native::tests`.

use super::f40;

/// Offset between the `f64` and the 40 bit exponent bias.
const REBIAS: u64 = 1023 - 127;
/// The bits of an `f64` fraction below the 32 bit significand, and their midpoint.
const TAIL: u64 = 0x1F_FFFF;
const HALF: u64 = 0x10_0000;
const FRAC40: u64 = 0x7FFF_FFFF;

#[inline(always)]
fn exp(v: u64) -> u64 {
    (v >> 52) & 0x7FF
}

/// Register value -> 40 bit value.
#[inline(always)]
pub(in crate::organ) fn to40(v: u64) -> u64 {
    let e = match exp(v) {
        0 => 0,
        0x7FF => 0xFF,
        e => e - REBIAS,
    };
    ((v >> 63) << 39) | (e << 31) | ((v >> 21) & FRAC40)
}

/// 40 bit value -> register value.
#[inline(always)]
pub(in crate::organ) fn from40(a: u64) -> u64 {
    let e = match (a >> 31) & 0xFF {
        0 => 0,
        0xFF => 0x7FF,
        e => e + REBIAS,
    };
    ((a >> 39) << 63) | (e << 52) | ((a & FRAC40) << 21)
}

/// Stored word -> register value (every bit of a zero or denormal word is kept).
#[inline(always)]
pub(in crate::organ) fn ld(word: u32) -> u64 {
    let e = (word >> 23) & 0xFF;
    if e.wrapping_sub(1) < 254 {
        return f64::from(f32::from_bits(word)).to_bits();
    }
    let w = u64::from(word);
    let top = if e == 0 { 0 } else { 0x7FF << 52 };
    ((w & 0x8000_0000) << 32) | ((w & 0x7FFF_FFFF) << 29) | top
}

/// Register value -> stored word: the top 32 bits of the 40 bit value (truncated).
#[inline(always)]
pub(in crate::organ) fn st(v: u64) -> u32 {
    let low = (v >> 29) as u32 & 0x7FFF_FFFF;
    // the rebiased exponent differs from the stored one by 128 in its low eight bits
    let flip = u32::from(exp(v).wrapping_sub(1) < 0x7FE) << 30;
    ((v >> 32) as u32 & 0x8000_0000) | (low ^ flip)
}

/// `p`, the host result of one operation, rounded to 32 bits; `None` when the integer routines
/// must decide.
#[inline(always)]
fn round(p: f64) -> Option<u64> {
    let b = p.to_bits();
    // exponents 897 ..= 1149: a normal 40 bit value that rounding cannot carry out of range
    if exp(b).wrapping_sub(REBIAS + 1) < 253 && b & TAIL != HALF {
        Some((b + HALF) & !TAIL)
    } else if b << 1 == 0 {
        Some(b)
    } else {
        None
    }
}

#[cold]
fn mul_slow(a: u64, b: u64) -> u64 {
    from40(f40::mul(to40(a), to40(b)))
}

/// A sum that landed on a midpoint of the 32 bit grid: the error of the host sum (2Sum) says on
/// which side the exact value lies, and an exact tie goes to the even significand. `None` when the
/// integer routine must decide (an exponent zero operand, or a result outside the normal range).
#[inline(always)]
fn midpoint(x: u64, y: u64) -> Option<u64> {
    let (fx, fy) = (f64::from_bits(x), f64::from_bits(y));
    let p = fx + fy;
    let b = p.to_bits();
    if exp(x) == 0 || exp(y) == 0 || exp(b).wrapping_sub(REBIAS + 1) >= 253 || b & TAIL != HALF {
        return None;
    }
    let v = p - fx;
    let error = (fx - (p - v)) + (fy - v);
    // the magnitude grows when the error has the sign of the sum
    let up = if error == 0.0 {
        (b >> 21) & 1
    } else {
        u64::from((error.to_bits() ^ b) >> 63 == 0)
    };
    Some((b + HALF - 1 + up) & !TAIL)
}

#[cold]
fn add_slow(a: u64, b: u64, sub: bool) -> u64 {
    let signed = if sub { b ^ (1 << 63) } else { b };
    midpoint(a, signed).unwrap_or_else(|| from40(f40::add(to40(a), to40(b), sub)))
}

#[inline(always)]
pub(in crate::organ) fn mul(a: u64, b: u64) -> u64 {
    round(f64::from_bits(a) * f64::from_bits(b)).unwrap_or_else(|| mul_slow(a, b))
}

/// A host sum or difference. Under flush-to-zero a tiny negative result of exponent zero words
/// comes out as `-0`, which may not be the firmware's zero, so the integer routine decides every
/// `-0`.
#[inline(always)]
fn round_sum(p: f64) -> Option<u64> {
    round(p).filter(|&v| v != 1 << 63)
}

#[inline(always)]
pub(in crate::organ) fn add(a: u64, b: u64) -> u64 {
    round_sum(f64::from_bits(a) + f64::from_bits(b)).unwrap_or_else(|| add_slow(a, b, false))
}

#[inline(always)]
pub(in crate::organ) fn sub(a: u64, b: u64) -> u64 {
    round_sum(f64::from_bits(a) - f64::from_bits(b)).unwrap_or_else(|| add_slow(a, b, true))
}

/// `PASS Fx` (a denormal reads as zero, Inf and NaN give all ones).
#[inline(always)]
pub(in crate::organ) fn pass(a: u64) -> u64 {
    match exp(a) {
        0 => a & (1 << 63),
        0x7FF => from40(f40::pass(to40(a))),
        _ => a,
    }
}

/// `float x by scale` of an integer word `x`.
#[inline(always)]
pub(in crate::organ) fn float_by(x: i32, scale: i32) -> u64 {
    // any `i32` has at most 32 significant bits: exact while the value stays in range
    if (scale.wrapping_add(126) as u32) <= 200 {
        (f64::from(x) * f64::from_bits(((1023 + i64::from(scale)) as u64) << 52)).to_bits()
    } else {
        from40(f40::float_by(x, scale))
    }
}

/// `clip Fx by Fy`.
pub(in crate::organ) fn clip(a: u64, b: u64) -> u64 {
    from40(f40::fclip(to40(a), to40(b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn next(s: &mut u64) -> u64 {
        *s ^= *s << 13;
        *s ^= *s >> 7;
        *s ^= *s << 17;
        *s
    }

    /// A 40 bit value: a zero, a special, a stored word or a full 32 bit significand, with
    /// exponents close together, at the ends of the range or anywhere.
    fn value(s: &mut u64) -> u64 {
        let r = next(s);
        let e = match r % 8 {
            0 => 0,
            1 => 255,
            2 => 1 + (r >> 40) % 4,
            3 => 251 + (r >> 40) % 4,
            4 => (r >> 40) % 256,
            _ => 110 + (r >> 40) % 24,
        };
        let frac = match (r >> 3) % 4 {
            0 => 0,
            1 => (r >> 8) & 0x7FFF_FF00,
            // few bits: sums and products of these hit the rounding midpoints
            2 => (r >> 8) & 0x7F00_0001 | ((r >> 33) & 1) << 15,
            _ => (r >> 8) & FRAC40,
        };
        (((r >> 7) & 1) << 39) | (e << 31) | frac
    }

    #[test]
    fn operations_equal_the_integer_routines() {
        compare_with_the_integer_routines();
    }

    /// Audio threads run with flush-to-zero on, and some hosts add denormals-are-zero. The
    /// register images of exponent zero words are `f64` denormals, so both modes are checked.
    #[test]
    fn operations_equal_the_integer_routines_with_denormals_flushed() {
        let _ftz = crate::flush_denormals::FlushDenormals::enable();
        compare_with_the_integer_routines();
        #[cfg(target_arch = "x86_64")]
        {
            let _daz = Daz::enable();
            compare_with_the_integer_routines();
        }
    }

    /// MXCSR bit 6 while alive (test only).
    #[cfg(target_arch = "x86_64")]
    struct Daz(u32);

    #[cfg(target_arch = "x86_64")]
    impl Daz {
        fn enable() -> Self {
            let mut before = 0u32;
            // SAFETY: reads and writes the SSE control register of this thread only.
            unsafe {
                std::arch::asm!("stmxcsr [{}]", in(reg) &mut before, options(nostack));
                let on = before | 1 << 6;
                std::arch::asm!("ldmxcsr [{}]", in(reg) &on, options(nostack));
            }
            Self(before)
        }
    }

    #[cfg(target_arch = "x86_64")]
    impl Drop for Daz {
        fn drop(&mut self) {
            // SAFETY: restores the value read by `enable` on the same thread.
            unsafe { std::arch::asm!("ldmxcsr [{}]", in(reg) &self.0, options(nostack)) }
        }
    }

    fn compare_with_the_integer_routines() {
        let mut s = 0x1234_5678_9ABC_DEF1_u64;
        let mut midpoints = 0;
        for i in 0..1_000_000 {
            let (a, mut b) = (value(&mut s), value(&mut s));
            if i % 5 == 0 {
                b = a ^ (1 << 39) ^ (next(&mut s) & 7);
            }
            let (x, y) = (from40(a), from40(b));
            assert_eq!((to40(x), to40(y)), (a, b));
            assert_eq!(to40(mul(x, y)), f40::mul(a, b), "mul {a:#x} {b:#x}");
            assert_eq!(to40(add(x, y)), f40::add(a, b, false), "add {a:#x} {b:#x}");
            assert_eq!(to40(sub(x, y)), f40::add(a, b, true), "sub {a:#x} {b:#x}");
            assert_eq!(to40(pass(x)), f40::pass(a), "pass {a:#x}");
            assert_eq!(to40(clip(x, y)), f40::fclip(a, b), "clip {a:#x} {b:#x}");
            let p = f64::from_bits(x) * f64::from_bits(y);
            midpoints += u32::from(p.to_bits() & TAIL == HALF);
        }
        assert!(midpoints > 100, "the midpoint path ran: {midpoints}");
    }

    /// A host sum on a midpoint of the 32 bit grid, exact or not: `a` one unit of the grid above
    /// one, `b` half a unit with something far below it on either side, or nothing.
    #[test]
    fn midpoint_sums_round_like_the_integer_routine() {
        let value = |sign: u64, e: u64, frac: u64| (sign << 39) | (e << 31) | frac;
        let mut seen = [0u32; 2];
        for lsb in 0..2 {
            for (sa, sb) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                // half a unit of the grid of 2.5, then tails that 53 bits cannot hold
                let half = value(sb, 95, 0);
                for (frac, e) in [(0, 95), (1, 95), (0x7FFF_FFFF, 94), (1, 100), (3, 101)] {
                    let b = if e == 95 {
                        half | frac
                    } else {
                        value(sb, e, frac)
                    };
                    let a = value(sa, 127, (1 << 29) | lsb);
                    for (a, b) in [(a, b), (b, a)] {
                        let (x, y) = (from40(a), from40(b));
                        assert_eq!(to40(add(x, y)), f40::add(a, b, false), "{a:#x} {b:#x}");
                        assert_eq!(to40(sub(x, y)), f40::add(a, b, true), "{a:#x} {b:#x}");
                        let p = f64::from_bits(x) + f64::from_bits(y);
                        seen[usize::from(p - f64::from_bits(x) == f64::from_bits(y))] +=
                            u32::from(p.to_bits() & TAIL == HALF);
                    }
                }
            }
        }
        assert!(
            seen[0] > 0 && seen[1] > 0,
            "inexact and exact midpoints: {seen:?}"
        );
    }

    #[test]
    fn float_by_equals_the_integer_routine() {
        let mut s = 0x9E37_79B9_7F4A_7C15_u64;
        for _ in 0..200_000 {
            let r = next(&mut s);
            let x = (r >> 20) as i32 >> ((r & 31) as u32);
            let scale = ((r >> 8) % 400) as i32 - 200;
            assert_eq!(
                to40(float_by(x, scale)),
                f40::float_by(x, scale),
                "{x} {scale}"
            );
        }
    }

    #[test]
    fn words_load_and_store_like_the_integer_registers() {
        let mut s = 0x0F1E_2D3C_4B5A_6978_u64;
        let specials = [0, 0x8000_0000, 1, 0x807F_FFFF, 0x7F80_0000, 0xFF80_0001];
        for i in 0..200_000 {
            let word = if i < specials.len() {
                specials[i]
            } else {
                next(&mut s) as u32
            };
            assert_eq!(to40(ld(word)), u64::from(word) << 8, "load {word:#x}");
            assert_eq!(st(ld(word)), word, "store {word:#x}");
            // a full 32 bit significand is truncated, not rounded
            let v = value(&mut s);
            assert_eq!(st(from40(v)), (v >> 8) as u32, "store {v:#x}");
        }
    }
}
