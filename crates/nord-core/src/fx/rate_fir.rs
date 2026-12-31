//! The two-channel FIR of the rate matcher ([`super::fw_rate_match`]) over its history ring.
//!
//! Each tap is interpolated between two adjacent rows of a kernel table. The taps run over
//! contiguous slices (the ring is split at its wrap once), so the loop carries no index
//! arithmetic or bounds check. The additions stay in tap order for each channel, so the result is
//! bit for bit that of the indexed loop. On x86-64 four taps are formed per SSE2 operation.

/// `sum of (lo[i] + (hi[i] - lo[i]) * w) * ring[(start + i) % N]` per channel, for every
/// `i < lo.len()`, added in order of `i`. `lo`, `hi` have the same length, at most `N`.
#[inline(always)]
pub(super) fn fir<const N: usize>(
    lo: &[f32],
    hi: &[f32],
    w: f32,
    ring: &[[f32; 2]; N],
    start: usize,
) -> [f32; 2] {
    let start = start % N;
    let first = lo.len().min(N - start);
    let mut acc = [0.0f32; 2];
    run(
        &mut acc,
        &lo[..first],
        &hi[..first],
        w,
        &ring[start..start + first],
    );
    run(
        &mut acc,
        &lo[first..],
        &hi[first..],
        w,
        &ring[..lo.len() - first],
    );
    acc
}

/// Adds `(lo[i] + (hi[i] - lo[i]) * w) * xs[i]` to `acc` in order of `i`, one tap at a time.
#[inline(always)]
fn run_scalar(acc: &mut [f32; 2], lo: &[f32], hi: &[f32], w: f32, xs: &[[f32; 2]]) {
    for ((&a, &b), x) in lo.iter().zip(hi).zip(xs) {
        let k = a + (b - a) * w;
        acc[0] += k * x[0];
        acc[1] += k * x[1];
    }
}

#[cfg(not(target_arch = "x86_64"))]
use run_scalar as run;

/// [`run_scalar`] with SSE2 (part of every x86-64 CPU): the taps and products are formed four at
/// a time, both channels share one register and are still added tap by tap, so each channel sees
/// the same operations in the same order.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn run(acc: &mut [f32; 2], lo: &[f32], hi: &[f32], w: f32, xs: &[[f32; 2]]) {
    use std::arch::x86_64::*;
    let n = lo.len().min(hi.len()).min(xs.len());
    let quads = n - n % 4;
    // SAFETY: SSE2 is baseline on x86-64. Every load reads elements `i..i + 4` of `lo` and `hi`
    // (16 bytes) and `i..i + 4` of `xs` (two loads of two frames) with `i + 4 <= quads <= n`, the
    // shortest of the three lengths; `acc` is 8 bytes. All loads and stores are unaligned ones.
    unsafe {
        let wv = _mm_set1_ps(w);
        let mut sum = _mm_castsi128_ps(_mm_loadl_epi64(acc.as_ptr().cast()));
        for i in (0..quads).step_by(4) {
            let l = _mm_loadu_ps(lo.as_ptr().add(i));
            let h = _mm_loadu_ps(hi.as_ptr().add(i));
            let k = _mm_add_ps(l, _mm_mul_ps(_mm_sub_ps(h, l), wv));
            let p01 = _mm_mul_ps(
                _mm_unpacklo_ps(k, k),
                _mm_loadu_ps(xs.as_ptr().add(i).cast()),
            );
            let p23 = _mm_mul_ps(
                _mm_unpackhi_ps(k, k),
                _mm_loadu_ps(xs.as_ptr().add(i + 2).cast()),
            );
            sum = _mm_add_ps(sum, p01);
            sum = _mm_add_ps(sum, _mm_movehl_ps(p01, p01));
            sum = _mm_add_ps(sum, p23);
            sum = _mm_add_ps(sum, _mm_movehl_ps(p23, p23));
        }
        _mm_storel_epi64(acc.as_mut_ptr().cast(), _mm_castps_si128(sum));
    }
    run_scalar(acc, &lo[quads..n], &hi[quads..n], w, &xs[quads..n]);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The loop `fir` replaces.
    fn indexed<const N: usize>(
        lo: &[f32],
        hi: &[f32],
        w: f32,
        ring: &[[f32; 2]; N],
        start: usize,
    ) -> [f32; 2] {
        let mut acc = [0.0f32; 2];
        for i in 0..lo.len() {
            let k = lo[i] + (hi[i] - lo[i]) * w;
            let x = ring[(start + i) % N];
            acc[0] += k * x[0];
            acc[1] += k * x[1];
        }
        acc
    }

    #[test]
    fn equals_the_indexed_loop_bit_for_bit_at_every_wrap_position() {
        let mut s = 0x2545_F491_u32;
        let mut next = || {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            // wide exponent spread, so a changed addition order would show
            f32::from_bits((s & 0x807F_FFFF) | ((100 + (s >> 24) % 50) << 23))
        };
        let mut ring = [[0.0f32; 2]; 64];
        for x in &mut ring {
            *x = [next(), next()];
        }
        for len in [0, 1, 2, 3, 31, 32, 34, 37, 38, 64] {
            let lo: Vec<f32> = (0..len).map(|_| next()).collect();
            let hi: Vec<f32> = (0..len).map(|_| next()).collect();
            for start in 0..130 {
                let w = 0.37;
                let got = fir(&lo, &hi, w, &ring, start).map(f32::to_bits);
                let want = indexed(&lo, &hi, w, &ring, start).map(f32::to_bits);
                assert_eq!(got, want, "len {len}, start {start}");
            }
        }
    }
}
