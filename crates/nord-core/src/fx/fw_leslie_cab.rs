//! The Leslie cabinet FIR tables of the user's own `bank0_CODE` (D20, D128: read at run time,
//! never tracked).
//!
//! The ARM holds each cabinet as `n` words, newest tap first (lag 0), each a signed 24-bit
//! fraction (`word * 2^-23`), converts them to `f32` and sends them to PNO core 1; lags `n..402`
//! stay 0 (`docs/research/leslie-cab-tables.md`). Lags 0..32 are the routine's own FIR, lags
//! 32..402 the SHARC+ FIR0 tail ([`super::fw_leslie_tail`]).

use super::fw_leslie_tail::{TailTaps, SW_TAPS, TAPS};

/// One cabinet table of the image.
#[derive(Clone, Copy)]
struct Cabinet {
    /// Byte offsets in `bank0_CODE` for OS v1.66 and v1.68.
    offsets: [usize; 2],
    /// Taps the ARM sends.
    len: usize,
    /// FNV-1a 64 of the `4 * len` bytes (a check value, not firmware content).
    fnv: u64,
}

/// Left (`DM 0x967FE..`) then right (`DM 0x96634..`) cabinet.
///
/// VERIFIED: ARM sender call sites `0xC02053AC` (363 taps, `0xC053BFA4`) and `0xC020533C` (398
/// taps, `0xC053CC3C`) of OS v1.66; all 402 lags of both equal the boot log's DM words bit for bit
/// (`tools/arm_leslie_cab.py check`); v1.68 holds the same bytes `0x3A0` later. Test
/// `a_named_os_update_file_gives_the_boot_log_taps`.
const CABINETS: [Cabinet; 2] = [
    Cabinet {
        offsets: [0x53_BFA4, 0x53_C344],
        len: 363,
        fnv: 0x104e_f404_3e69_784f,
    },
    Cabinet {
        offsets: [0x53_CC3C, 0x53_CFDC],
        len: 398,
        fnv: 0x38ea_73ba_836d_4dfa,
    },
];

/// The tail taps (DM order: index 0 is lag 401) from an unpacked `bank0_CODE`.
pub(super) fn tail_from_code(code: &[u8]) -> Result<TailTaps, String> {
    tail_from(code, &CABINETS)
}

fn tail_from(code: &[u8], cabinets: &[Cabinet; 2]) -> Result<TailTaps, String> {
    let mut words = Vec::with_capacity(2 * TAPS);
    for cab in cabinets {
        let table = cab
            .offsets
            .iter()
            .filter_map(|&at| code.get(at..at + 4 * cab.len))
            .find(|b| crate::firmware_setting::fnv1a64(b) == cab.fnv)
            .ok_or("Leslie cabinet table not found (OS v1.66 and v1.68 are known)")?;
        words.extend((SW_TAPS..SW_TAPS + TAPS).rev().map(|lag| {
            table
                .get(4 * lag..4 * lag + 4)
                .map_or(0, |b| q23_bits([b[0], b[1], b[2]]))
        }));
    }
    TailTaps::from_words(&words)
}

/// The `f32` bits of a signed 24-bit fraction (the fourth byte of the word is not read).
fn q23_bits(b: [u8; 3]) -> u32 {
    let v = i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8;
    (v as f32 * 2.0f32.powi(-23)).to_bits()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_24_bit_word_is_a_signed_fraction() {
        assert_eq!(f32::from_bits(q23_bits([0, 0, 0x40])), 0.5);
        assert_eq!(f32::from_bits(q23_bits([0, 0, 0xc0])), -0.5);
        assert_eq!(q23_bits([0; 3]), 0);
    }

    /// A synthetic image: the word of lag `k` is `k + 1`, `len` words.
    fn image(len: [usize; 2]) -> (Vec<u8>, [Cabinet; 2]) {
        let mut code = vec![0xffu8; 0x2000];
        let cabs = [0, 1].map(|c| {
            let at = 0x100 + c * 0x800;
            for k in 0..len[c] {
                code[at + 4 * k..at + 4 * k + 4].copy_from_slice(&(k as u32 + 1).to_le_bytes());
            }
            Cabinet {
                offsets: [0x1f00, at],
                len: len[c],
                fnv: crate::firmware_setting::fnv1a64(&code[at..at + 4 * len[c]]),
            }
        });
        (code, cabs)
    }

    #[test]
    fn the_tail_runs_from_lag_401_down_to_lag_32_and_pads_with_zero() {
        let (code, cabs) = image([363, 398]);
        let got = tail_from(&code, &cabs).unwrap();
        let word = |lag: usize, len: usize| {
            if lag < len {
                q23_bits([(lag + 1) as u8, ((lag + 1) >> 8) as u8, 0])
            } else {
                0
            }
        };
        let want: Vec<u32> = [363, 398]
            .iter()
            .flat_map(|&n| (32..402).rev().map(move |lag| word(lag, n)))
            .collect();
        assert_eq!(got, TailTaps::from_words(&want).unwrap());
    }

    #[test]
    fn an_unknown_image_is_rejected() {
        let e = tail_from_code(&[0; 64]).unwrap_err();
        assert!(e.contains("not found"), "{e}");
        let (mut code, cabs) = image([363, 398]);
        code[0x100] ^= 1;
        assert!(tail_from(&code, &cabs).is_err());
    }

    /// VERIFIED: FNV-1a 64 of the `tools/fx_leslie_tail.py` file of the v1.66 boot log.
    const BOOT_LOG_TAPS_FNV: u64 = 0x3040_4b83_45d6_3a90;

    /// Runs when `NS4_WAVE_TABLES` names an OS update file (never in CI, D128).
    #[test]
    fn a_named_os_update_file_gives_the_boot_log_taps() {
        let Ok(path) = std::env::var("NS4_WAVE_TABLES") else {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        };
        let code = crate::dsp_image::bank0_code(std::path::Path::new(path.trim())).unwrap();
        let taps = tail_from_code(&code).unwrap();
        assert_eq!(
            TailTaps::from_setting(Some(&path)).unwrap().as_deref(),
            Some(&taps)
        );
        // the 740 words `tools/fx_leslie_tail.py` writes from the v1.66 boot log
        assert_eq!(taps.fnv(), BOOT_LOG_TAPS_FNV);
    }
}
