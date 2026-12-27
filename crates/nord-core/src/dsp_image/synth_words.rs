//! Test support: synth DSP image words and listing immediates read from the user's v1.66 update
//! file (`NS4_OS_UPDATE_166`, or `NS4_OS_UPDATES`, else `NS4_WAVE_TABLES` as the other synth image
//! tests use), so a tagged synth constant is compared with firmware bytes. Without the file the
//! tests print `skipped: no file` and return early.

use super::{bank0_code, image_of, ldr, test_matrix};
use std::path::{Path, PathBuf};

/// [`test_matrix::for_each_update`], or the `NS4_WAVE_TABLES` file when no update variable is set.
fn for_each_synth_update(mut f: impl FnMut(u32, &Path)) {
    let unset = ["NS4_OS_UPDATE_166", "NS4_OS_UPDATE_168", "NS4_OS_UPDATES"]
        .iter()
        .all(|v| std::env::var_os(v).is_none());
    match std::env::var_os("NS4_WAVE_TABLES").map(PathBuf::from) {
        Some(p) if unset && p.is_file() => f(test_matrix::verified_container_version(&p), &p),
        _ => test_matrix::for_each_update(f),
    }
}

/// `(download index, core index)` of ORG core 2, the synth voice core the listings cite.
pub(crate) const ORG_CORE2: (usize, usize) = (2, 1);
/// PNO core 2.
pub(crate) const PNO_CORE2: (usize, usize) = (super::PNO, 1);

/// Flat SRAM image of one core.
pub(crate) struct Sram(Vec<u8>);

impl Sram {
    /// 32-bit word at DM word address `a`.
    pub(crate) fn dm(&self, a: u32) -> u32 {
        ldr::dm_word(&self.0, a)
    }

    /// Float32 word at DM word address `a`.
    pub(crate) fn dmf(&self, a: u32) -> f32 {
        f32::from_bits(self.dm(a))
    }

    fn parcel(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.0[at], self.0[at + 1]])
    }

    /// Immediate of the 48-bit `Rn = imm32` instruction at listing byte offset `at`
    /// (`tools/sharc_visa.py` prints the same offsets). Panics on another instruction.
    pub(crate) fn imm(&self, at: usize) -> u32 {
        let op = self.parcel(at);
        assert_eq!(op & 0xFFF0, 0x0F00, "{at:#x} is not an immediate load");
        u32::from(self.parcel(at + 2)) << 16 | u32::from(self.parcel(at + 4))
    }
}

/// Runs `f` on the unpacked `bank0_CODE` of the v1.66 update file.
pub(crate) fn with_code(mut f: impl FnMut(&[u8])) {
    for_each_synth_update(|os, path| {
        if os == 166 {
            f(&bank0_code(path).expect("bank0_code"));
        }
    });
}

/// Runs `f` on the SRAM image of `(download index, core index)` of the v1.66 update file.
pub(crate) fn with_core(at: (usize, usize), mut f: impl FnMut(&Sram)) {
    for_each_synth_update(|os, path| {
        if os != 166 {
            return;
        }
        let code = bank0_code(path).expect("bank0_code");
        let image = image_of(&code, at.0).expect("DSP image");
        f(&Sram(ldr::core_sram(image, at.1).expect("core SRAM")));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_immediate_load_reads_as_opcode_then_high_and_low_half() {
        let mut m = vec![0u8; 16];
        m[..6].copy_from_slice(&[0x03, 0x0f, 0xb0, 0x40, 0x34, 0x12]);
        m[8..12].copy_from_slice(&0x1122_3344u32.to_le_bytes());
        let s = Sram(m);
        assert_eq!(s.imm(0), 0x40B0_1234);
        assert_eq!(s.dm(2), 0x1122_3344);
    }
}
