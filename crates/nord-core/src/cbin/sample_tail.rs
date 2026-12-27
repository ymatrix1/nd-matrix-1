//! The 1-pole tail the SY unpacker runs on every decoded frame of an `.nsmp4` stroke,
//! `y[n] = -c1 x[n] + c0 y[n-1]`, per channel and at the stroke's own sample rate
//! (`docs/research/sample-deemphasis.md`, D1317).
//!
//! EMPIRICAL (selector): `\0stk` payload byte `+0x37` is the stroke field the ARM compares at
//! `0xC01E0D38..0xC01E0D50` (OS v1.66); `0`, `1`, `2` load the pairs of the literal pool
//! `0xC01E23B8..0xC01E23C8` and the ARM sends them to the SY voice record (`rec + 0x20 / 0x21`).
//! The messages of 194 factory multisamples agree with the byte on all 194
//! (`tools/nsmp4_tail_census.py check`; the 195th has no zone for the test note).
//! VERIFIED (filter): the SY unpacker output equals the decoded stroke through this recurrence
//! (`the_unpacker_decodes_the_chain_stream_to_the_note`, `sy-pitch-entry-writer.md` s8). That test
//! passes without running unless `NS4_LLE_DIR` holds the SY images (made by
//! `tools/ns4_dsp_raw.py`, not `ns4_dsp_ldr.py`), so CI does not check this part.

/// Offset of the tail selector in the `\0stk` payload.
pub const STK_TAIL_OFFSET: usize = 0x37;

/// `(c0, c1)` of the tail selector `mode`; `None` for the pass-through (`0`, the pair `0, -1`).
///
/// VERIFIED: the bit patterns of the ARM literal pool (module note). ASSUMED: an unknown `mode`
/// passes through (the ARM compares only 0, 1 and 2; no factory stroke holds another value).
/// Checked by `tests::the_pairs_are_the_arm_literal_pool`.
#[must_use]
pub fn tail_coefficients(mode: u8) -> Option<(f32, f32)> {
    match mode {
        1 => Some((f32::from_bits(0x3f2f_8a09), f32::from_bits(0xbea0_ebee))),
        2 => Some((f32::from_bits(0x3f12_8f5c), f32::from_bits(0xbeda_e148))),
        _ => None,
    }
}

/// The frames of `pcm` after the tail of `(c0, c1)`, from a zero state at the stroke start.
#[must_use]
pub fn apply_tail(pcm: &[f32], (c0, c1): (f32, f32)) -> Vec<f32> {
    let mut y = 0.0f32;
    pcm.iter()
        .map(|&x| {
            y = -c1 * x + c0 * y;
            y
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_firmware_pairs_have_unit_dc_gain_and_cut_the_top() {
        assert_eq!(tail_coefficients(0), None);
        assert_eq!(tail_coefficients(3), None);
        for (mode, at_nyquist) in [(1, 0.1865), (2, 0.2718)] {
            let k = tail_coefficients(mode).unwrap();
            let dc = apply_tail(&[1.0; 200], k);
            assert!((dc[199] - 1.0).abs() < 1e-5, "mode {mode}: {}", dc[199]);
            let alt: Vec<f32> = (0..200)
                .map(|n| if n % 2 == 0 { 1.0 } else { -1.0 })
                .collect();
            let top = apply_tail(&alt, k)[199].abs();
            assert!((top - at_nyquist).abs() < 1e-3, "mode {mode}: {top}");
        }
    }

    #[test]
    fn the_first_frame_starts_from_silence() {
        let k = tail_coefficients(2).unwrap();
        assert_eq!(apply_tail(&[2.0], k), vec![-k.1 * 2.0]);
        assert!(apply_tail(&[], k).is_empty());
    }

    /// The literal pool of the OS update file (`NS4_WAVE_TABLES`; skips without it): the words
    /// `c1(2), c0(2), c0(1), c1(1)` at `0x1E23B8` (v1.68: `0x1E2378`).
    #[test]
    fn the_pairs_are_the_arm_literal_pool() {
        let Ok(path) = std::env::var(crate::render_opts_wave::WAVE_TABLES_ENV) else {
            nord_testskip::skip(
                "NS4_WAVE_TABLES unset: skipping a test that needs the OS update file",
            );
            return;
        };
        let code = crate::dsp_image::bank0_code(std::path::Path::new(path.trim())).unwrap();
        let ((a0, a1), (b0, b1)) = (tail_coefficients(1).unwrap(), tail_coefficients(2).unwrap());
        let ours: Vec<u8> = [b1, b0, a0, a1]
            .iter()
            .flat_map(|x| x.to_bits().to_le_bytes())
            .collect();
        assert!(
            [0x1E_23B8, 0x1E_2378]
                .into_iter()
                .any(|at| code[at..at + 16] == ours[..]),
            "pool mismatch"
        );
    }
}
