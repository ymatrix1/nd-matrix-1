//! Bit-exact fast phase wrap for the audio path.
//!
//! `x % m` on `f32` is a call to the C library `fmodf` (tens of nanoseconds). Oscillator and LFO
//! phases advance by less than one period per sample, so `x` is nearly always in `[0, 2m)`, where
//! the remainder is `x` or the exact difference `x - m`. [`wrap_pos`] handles those two cases
//! inline and defers to `%` for everything else, so it returns exactly the bits of `x % m`.

/// `x % m` for `m > 0`, bit-identical to the `%` operator.
///
/// * `0 <= x < m`: the remainder is `x` itself (also for `-0.0` and `+0.0`).
/// * `m <= x < 2m`: the quotient is 1 and `x - m` is exact (Sterbenz lemma: `m / 2 <= x <= 2m`).
/// * anything else (negative, `>= 2m`, NaN, infinite): `x % m`.
#[inline(always)]
pub fn wrap_pos(x: f32, m: f32) -> f32 {
    if (0.0..m).contains(&x) {
        x
    } else if (m..2.0 * m).contains(&x) {
        x - m
    } else {
        x % m
    }
}

/// `x.rem_euclid(m)` for `m > 0`, bit-identical to the method without its `fmodf` call while
/// `-m < x < m`, where the remainder `x % m` is `x` itself. Anything else defers to the method.
#[inline(always)]
pub fn rem_euclid_near(x: f32, m: f32) -> f32 {
    if (0.0..m).contains(&x) {
        x
    } else if x < 0.0 && x > -m {
        x + m
    } else {
        x.rem_euclid(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    #[test]
    fn matches_the_remainder_operator_bit_for_bit() {
        let mut state = 0x9E37_79B9u32;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state
        };
        let specials = [
            0.0f32,
            -0.0,
            1.0,
            -1.0,
            2.0,
            TAU,
            -TAU,
            2.0 * TAU,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::MIN_POSITIVE,
            1.0e-30,
            3.0e9,
        ];
        for m in [1.0f32, TAU, 0.75] {
            for x in specials {
                assert_eq!(wrap_pos(x, m).to_bits(), (x % m).to_bits(), "{x} % {m}");
            }
            for _ in 0..200_000 {
                // spread over [-1, 3m) with exact boundaries hit by the bit patterns of m and 2m
                let u = next() as f32 / u32::MAX as f32;
                let x = (u * 4.0 - 1.0) * m;
                assert_eq!(wrap_pos(x, m).to_bits(), (x % m).to_bits(), "{x} % {m}");
            }
            for x in [m, 2.0 * m, f32::from_bits(m.to_bits() - 1)] {
                assert_eq!(wrap_pos(x, m).to_bits(), (x % m).to_bits(), "{x} % {m}");
                let up = f32::from_bits(x.to_bits() + 1);
                assert_eq!(wrap_pos(up, m).to_bits(), (up % m).to_bits(), "{up} % {m}");
            }
        }
    }

    #[test]
    fn matches_rem_euclid_bit_for_bit() {
        for m in [1.0f32, TAU, 4096.0, 8192.0] {
            let edges = [0.0, -0.0, m, -m, 2.0 * m, -1.0e-30, -1.0e-9, 1.0e-30];
            for x in edges.into_iter().chain([f32::INFINITY, f32::NEG_INFINITY]) {
                assert_eq!(
                    rem_euclid_near(x, m).to_bits(),
                    x.rem_euclid(m).to_bits(),
                    "{x} rem_euclid {m}"
                );
            }
            assert!(rem_euclid_near(f32::NAN, m).is_nan());
            // a stride through every bit pattern of the finite values
            for bits in (0..=u32::MAX).step_by(65_521) {
                let x = f32::from_bits(bits);
                if x.is_nan() {
                    continue;
                }
                for x in [x, x % (3.0 * m)] {
                    assert_eq!(
                        rem_euclid_near(x, m).to_bits(),
                        x.rem_euclid(m).to_bits(),
                        "{x} rem_euclid {m}"
                    );
                }
            }
        }
    }
}
