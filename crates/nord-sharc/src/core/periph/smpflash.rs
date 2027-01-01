//! The SMP sample flash behind the external-port banks 1 to 3 (OQ41, D191, opt-in).
//!
//! The SMP page routine (`0x1C0C25`, `0x1C0DA8`, listing `0x3818B4..0x381AB4`) starts a stroke page
//! with a direct read of the page header word, then the audio ISR refills the stream ring with
//! external-port DMA chains. The address arithmetic, from the listing:
//!
//! | Step | Code | Tag |
//! |---|---|---|
//! | page address `R7 = DM(0xB237B + rec[-11] + (rec[-10] >> g)) + (rec[-10] & (2^g - 1)) * s`, `(g, s) = (6, 0x3FE)` for a stereo stroke (`rec[-21] != 0`), `(7, 0x1FF)` for mono | `0x3818C2..0x3818FC`, `0x3819A8..0x3819E2` | VERIFIED: directory base and strides (`tests::the_smp_page_routine_uses_the_bank_windows_and_directory_of_the_flash_model`); EMPIRICAL: shifts and record offsets |
//! | latch `R9 = R7 >> 24`, `R7 &= 0xFFFFFF`; `DM(0x8000000 + R7) = R9`; the header word is `DM(0x4000000 + R7)` | `0x3818FE..0x381928`, `0x3819E4..0x381A10` | VERIFIED (listing, `tests::the_smp_page_routine_uses_the_bank_windows_and_directory_of_the_flash_model`) |
//! | the DMA chain reads bank 3 at `0xC000000 + R7 + position` into the ring (`rec[-14]`), the latch address in bank 2 first | `0x381AA4..0x381AB4`, `0x381B00..0x381CCA`; [`smp-page-refill.csv`](../../../../../docs/research/data/smp-page-refill.csv) | EMPIRICAL (run) |
//!
//! To upgrade (shifts and record offsets): a listing test on those instructions.
//! To upgrade (bank 3 row): a test that runs the refill on the SMP image and fails on a
//! changed bank 3 base.
//!
//! So all three banks are one 16-bit-word flash: the **flash word address** is
//! `latch << 24 | (ext & 0xFFFFFF)`, bank 1 returns the word at it (the page header), bank 2 takes
//! the latch (the written data, not the address) and bank 3 returns the word at it. A word is the
//! big-endian 16 bits of the `.npno` byte stream (`smp-voice.md` s4: the payload words go to the
//! ring unchanged, one per DM word). The file sits at flash word `base` (the file word `i` is the
//! flash word `base + i`).
//!
//! Which flash word holds the file is decided by the ARM through the directory
//! `DM(0xB237B + i)` (its flash file system); the harness has no such system, so [`SmpFlash::dir_value`]
//! gives the linear directory `65408 * i` (a group of 64 stereo pages of 1022 words, or 128 mono
//! pages of 511 words, is 65408 words) and the descriptor law `docs/research/smp-page-refill.md`
//! fixes `base = 65408 * rec[-11] + 74` for that directory.
use std::collections::BTreeMap;

/// External banks seen by the page routine (VERIFIED, listing): header read, latch write, data read.
/// Checked against the image by
/// `tests::the_smp_page_routine_uses_the_bank_windows_and_directory_of_the_flash_model` (`NS4_LLE_DIR`).
pub const BANK1: u32 = 0x0400_0000;
pub const BANK2: u32 = 0x0800_0000;
pub const BANK3: u32 = 0x0C00_0000;
/// Words of each bank window (24 address bits, VERIFIED: `R7 &= 0xFFFFFF`).
/// Checked against the image by
/// `tests::the_smp_page_routine_uses_the_bank_windows_and_directory_of_the_flash_model` (`NS4_LLE_DIR`).
pub const BANK_WORDS: u32 = 0x0100_0000;
/// Words of a directory group: `64 * 1022 = 128 * 511` (VERIFIED, listing strides `0x3FE`, `0x1FF`).
/// Checked against the image by
/// `tests::the_smp_page_routine_uses_the_bank_windows_and_directory_of_the_flash_model` (`NS4_LLE_DIR`).
pub const GROUP_WORDS: u32 = 65_408;
/// Base of the page directory in DM (VERIFIED, `I0 = 0xB237B`).
/// Checked against the image by
/// `tests::the_smp_page_routine_uses_the_bank_windows_and_directory_of_the_flash_model` (`NS4_LLE_DIR`).
pub const DIR_BASE: u32 = 0xB_237B;

/// The flash images and their address latch.
#[derive(Debug, Default)]
pub struct SmpFlash {
    bytes: Vec<u8>,
    base: u64,
    /// Further files ([`SmpFlash::add`]) with the base of each, `None` until placed.
    more: Vec<(Vec<u8>, Option<u64>)>,
    latch: u32,
    /// Reads served, by bank (1 header words, 3 data words).
    pub reads: BTreeMap<u32, u64>,
    /// Reads that fell outside the image (answered 0).
    pub outside: u64,
}

impl SmpFlash {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            ..Self::default()
        }
    }

    /// Words of the first image.
    pub fn words(&self) -> u64 {
        self.bytes.len() as u64 / 2
    }

    /// Adds a further file and returns its number (the first is 0). It serves no read until
    /// [`SmpFlash::set_file_base`] places it.
    pub fn add(&mut self, bytes: Vec<u8>) -> usize {
        self.more.push((bytes, None));
        self.more.len()
    }

    /// Words of file `file`, `None` when there is no such file.
    pub fn file_words(&self, file: usize) -> Option<u64> {
        match file {
            0 => Some(self.words()),
            n => self.more.get(n - 1).map(|f| f.0.len() as u64 / 2),
        }
    }

    /// Flash word of word 0 of file `file`; `None` when there is no such file or it is not placed.
    pub fn file_base(&self, file: usize) -> Option<u64> {
        match file.checked_sub(1) {
            None => Some(self.base),
            Some(n) => self.more.get(n)?.1,
        }
    }

    /// Places word 0 of file `file` at flash word `base`; `false` when there is no such file.
    pub fn set_file_base(&mut self, file: usize, base: u64) -> bool {
        match file.checked_sub(1) {
            None => self.base = base,
            Some(n) => match self.more.get_mut(n) {
                Some(f) => f.1 = Some(base),
                None => return false,
            },
        }
        true
    }

    pub fn latch(&self) -> u32 {
        self.latch
    }

    /// Places file word 0 at flash word `base`.
    pub fn set_base(&mut self, base: u64) {
        self.base = base;
    }

    pub fn base(&self) -> u64 {
        self.base
    }

    /// Whether `ext` is in one of the three bank windows.
    pub fn covers(ext: u32) -> bool {
        [BANK1, BANK2, BANK3]
            .iter()
            .any(|b| (*b..*b + BANK_WORDS).contains(&ext))
    }

    /// Flash word address of external word `ext` under the current latch.
    pub fn flash_word(&self, ext: u32) -> u64 {
        u64::from(self.latch) << 24 | u64::from(ext & 0xFF_FFFF)
    }

    /// The word a read of `ext` returns (bank 1 or 3), `None` for another address.
    pub fn read(&mut self, ext: u32) -> Option<u32> {
        let bank = [BANK1, BANK3]
            .into_iter()
            .find(|b| (*b..*b + BANK_WORDS).contains(&ext))?;
        *self.reads.entry(bank).or_default() += 1;
        let fw = self.flash_word(ext);
        let word = |bytes: &[u8], base: u64| {
            let a = usize::try_from(fw.wrapping_sub(base).checked_mul(2)?).ok()?;
            let two = bytes.get(a..a.checked_add(2)?)?;
            Some(u32::from(u16::from_be_bytes([two[0], two[1]])))
        };
        let found = word(&self.bytes, self.base).or_else(|| {
            self.more
                .iter()
                .find_map(|(bytes, base)| word(bytes, (*base)?))
        });
        Some(match found {
            Some(w) => w,
            None => {
                self.outside += 1;
                0
            }
        })
    }

    /// A write of `value` to `ext`: a bank 2 write sets the latch (the data, not the address).
    pub fn write(&mut self, ext: u32, value: u32) -> bool {
        if !(BANK2..BANK2 + BANK_WORDS).contains(&ext) {
            return false;
        }
        self.latch = value & 0xFF;
        true
    }

    /// Directory word `i` of the linear directory (see the module text).
    pub fn dir_value(i: u32) -> u32 {
        i.wrapping_mul(GROUP_WORDS)
    }

    /// Flash base word of a file whose directory index starts at `rec11` (`rec[-11]`).
    pub fn base_for(rec11: u32) -> u64 {
        u64::from(rec11) * u64::from(GROUP_WORDS) + 74
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flash() -> SmpFlash {
        SmpFlash::new((0u8..=255).collect())
    }

    #[test]
    fn a_further_file_serves_reads_once_placed() {
        let mut f = flash();
        let n = f.add(vec![0xAB, 0xCD]);
        assert_eq!((n, f.file_words(n), f.file_words(2)), (1, Some(1), None));
        f.set_base(1000);
        assert_eq!(f.read(BANK1), Some(0), "not placed: word 0 is outside");
        assert_eq!(f.outside, 1);
        assert_eq!((f.file_base(0), f.file_base(n)), (Some(1000), None));
        assert!(f.set_file_base(n, 5000));
        assert_eq!(f.read(BANK1 + 5000), Some(0xABCD));
        assert_eq!(
            f.read(BANK1 + 1000),
            Some(0x0001),
            "the first file is unchanged"
        );
        assert!(!f.set_file_base(2, 0));
    }

    #[test]
    fn bank_windows_are_the_three_banks_only() {
        assert!(SmpFlash::covers(BANK1) && SmpFlash::covers(BANK2 + 5) && SmpFlash::covers(BANK3));
        assert!(!SmpFlash::covers(0x0000_1000) && !SmpFlash::covers(0x1000_0000));
    }

    #[test]
    fn a_read_returns_the_big_endian_word_of_the_file() {
        let mut f = flash();
        assert_eq!(f.read(BANK3 + 1), Some(0x0203));
        assert_eq!(f.read(BANK1), Some(0x0001));
        assert_eq!(f.read(BANK2), None, "bank 2 is write only");
        assert_eq!(f.reads[&BANK3], 1);
    }

    #[test]
    fn the_latch_supplies_the_upper_address_bits_and_base_shifts_the_file() {
        let mut f = flash();
        assert!(f.write(BANK2 + 7, 3) && f.latch() == 3);
        assert!(!f.write(BANK3, 1));
        f.set_base(3u64 << 24 | 10);
        assert_eq!(f.read(BANK3 + 10), Some(0x0001));
        assert_eq!(f.read(BANK3 + 11), Some(0x0203));
        assert_eq!(f.read(BANK3 + 9), Some(0), "before the file");
        assert_eq!(f.outside, 1);
    }

    #[test]
    fn linear_directory_and_base_match_the_descriptor_law() {
        // flash word of page v with directory index rec11: dir[rec11 + (v >> 6)] + 1022 * (v & 63)
        let (rec11, v) = (28_271u32, 40_574u32);
        let w = u64::from(SmpFlash::dir_value(rec11 + (v >> 6))) + 1022 * u64::from(v & 63);
        // file word of the page = 1022 * v - 74 (file byte offset 2044 * v - 148)
        assert_eq!(w - SmpFlash::base_for(rec11), 1022 * u64::from(v) - 74);
    }
}
