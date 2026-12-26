//! `f32::floor` and `f32::round` as inline code, bit for bit for every non-NaN input.
//!
//! The baseline x86-64 build has no SSE4.1, so the standard methods are calls into the C library;
//! on the per-voice and per-sample paths of the engine that call cost shows in the block time.

/// From `2^23` on every finite `f32` is an integer.
const INTEGRAL: f32 = 8_388_608.0;

/// `x.floor()`. A NaN stays a NaN (quietened), as in the library.
#[inline(always)]
pub(crate) fn floor(x: f32) -> f32 {
    // `partial_cmp` so that NaN takes the pass-through branch.
    if x.abs().partial_cmp(&INTEGRAL) != Some(std::cmp::Ordering::Less) {
        return x + 0.0;
    }
    let t = x as i32 as f32;
    let r = if t > x { t - 1.0 } else { t };
    // floor keeps the sign of its argument, also on a zero result
    r.copysign(x)
}

/// `x.round()` (half away from zero). A NaN stays a NaN (quietened), as in the library.
#[inline(always)]
pub(crate) fn round(x: f32) -> f32 {
    if x.abs().partial_cmp(&INTEGRAL) != Some(std::cmp::Ordering::Less) {
        return x + 0.0;
    }
    let t = x as i32 as f32;
    // exact: `t` and `x` share the exponent range (Sterbenz)
    let d = x - t;
    let up = f32::from(u8::from(d >= 0.5));
    let down = f32::from(u8::from(d <= -0.5));
    (t + up - down).copysign(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(x: f32) {
        for (got, want) in [(floor(x), x.floor()), (round(x), x.round())] {
            if x.is_nan() {
                assert!(got.is_nan());
            } else {
                assert_eq!(got.to_bits(), want.to_bits(), "{x} ({:#010x})", x.to_bits());
            }
        }
    }

    #[test]
    fn equals_the_library_on_a_stride_of_every_bit_pattern() {
        for bits in (0..=u32::MAX).step_by(4_093) {
            same(f32::from_bits(bits));
        }
    }

    #[test]
    fn equals_the_library_around_integers_halves_and_the_limits() {
        for base in [
            0.0f32,
            0.5,
            1.0,
            1.5,
            2.5,
            127.0,
            127.5,
            8_388_607.5,
            INTEGRAL,
            2e9,
            4e9,
        ] {
            for x in [base, -base] {
                for n in -3i32..=3 {
                    same(f32::from_bits(x.to_bits().wrapping_add_signed(n)));
                }
            }
        }
        for x in [
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NAN,
            f32::MIN_POSITIVE,
            f32::MAX,
        ] {
            same(x);
            same(-x);
        }
    }
}
