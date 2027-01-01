//! A served sound library: the native equivalent of the Python `LibraryStub`
//! (`tools/arm_piano_load.py`, `docs/research/piano-sound-load.md` s1).
//!
//! The firmware keeps its sound library on FAT-like volumes behind two functions: the file read
//! `0xC0094EA0(storage, entry, offset, buf, len)` (`len` on the stack) and the directory lookup
//! `0xC0096264(storage, entry, out)`. Without a storage model both find nothing and the sound pool
//! stays empty (`docs/research/a52-end-to-end.md`). [`Library`] answers them from files the caller
//! reads at run time (D20: no sound data in the repository); the two hooks record every call and
//! its return value in [`Library::calls`].
//!
//! Return convention: 0 = served. VERIFIED: the firmware's own lookup and read return 0 on success,
//! `crates/nord-lle/tests/ffs_read_result.rs` (`NS4_LLE_DIR`). ASSUMED: the stub's 1 for no such
//! entry; the firmware returns 6 there, and any non zero value is an error to the loader.

use super::Machine;
use std::collections::BTreeMap;

/// Size of the device header the loader reads before the file body.
/// EMPIRICAL: `piano-sound-load.md` s1 (Python `LibraryStub`); the loader accepted a file with
/// this layout and `bind_library` shows load status 0 (`a52-library-bind.md` s1, `arm_sound_probe
/// --npno`); no firmware-free check.
pub const DEVICE_HEADER: usize = 0xB0;
/// Offset of the type word in the device header and its piano value (`'onpn'` little-endian).
/// EMPIRICAL: same source and check as [`DEVICE_HEADER`].
pub const TYPE_OFFSET: usize = 0xA4;
pub const PIANO_TYPE_WORD: u32 = 0x6E70_6E6F;
/// Offset of the piano's flash directory index in the device header: the ARM copies the `u16`
/// there into `rec[-11]` of the SMP stroke descriptor. VERIFIED: the descriptor follows the
/// header bytes (`lle-smp-second-piano.md` s1), and two files at two indices are read without a
/// wrong word, checked by `the_smp_pages_in_a_second_piano_from_its_own_file`.
pub const DIR_INDEX_OFFSET: usize = TYPE_OFFSET;
/// Directory groups between two served pianos. ASSUMED layout choice: 0x1000 groups of 65,408
/// words hold 512 MB, the largest file `live_flash` accepts.
pub const DIR_INDEX_STEP: u16 = 0x1000;
/// Pianos whose index fits below the first one.
pub const DIR_SLOTS: usize = 7;

/// Directory index of the piano served in `slot` (0 = the first). Slot 0 keeps the low half of
/// [`PIANO_TYPE_WORD`], the index every single piano run had before.
pub const fn dir_index(slot: usize) -> u16 {
    (PIANO_TYPE_WORD as u16).wrapping_sub((slot as u16).wrapping_mul(DIR_INDEX_STEP))
}

/// [`device_image`] of the piano served in `slot`, with [`dir_index`] in the header.
pub fn device_image_in_slot(npno: &[u8], name: &str, slot: usize) -> Vec<u8> {
    let mut image = device_image(npno, name);
    image[DIR_INDEX_OFFSET..DIR_INDEX_OFFSET + 2].copy_from_slice(&dir_index(slot).to_le_bytes());
    image
}
/// The backup file carries `CNSP` at `0x2C`; the loader reads it at [`DEVICE_HEADER`].
pub const BACKUP_CNSP_OFFSET: usize = 0x2C;
/// Calls kept in [`Library::calls`]; later ones only increment the counters.
pub const CALL_CAP: usize = 512;

/// Which of the two hooked functions a call was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibFn {
    Read,
    Lookup,
}

/// One recorded call: arguments (`r0..r3`, then the stack word for a read), result and whether
/// the entry was served.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LibCall {
    pub which: LibFn,
    pub args: [u32; 4],
    pub stack0: u32,
    pub ret: u32,
}

/// Files by entry id (`entry | volume << 14` is the pool id the loader stores; the functions get
/// the plain entry).
#[derive(Clone, Debug, Default)]
pub struct Library {
    pub files: BTreeMap<u32, Vec<u8>>,
    /// Directory kind word (`out + 0xC`): 0 loads the header block and the 38 stroke records, 2
    /// only the header block (`piano-sound-load.md` s1).
    pub kind: u32,
    /// Sample descriptor: the word at `out + 4` is the file length too (the sample loader subtracts
    /// `0xC + 0x68` from it; the piano loader ignores it). EMPIRICAL: `tools/arm_sample_probe.py`
    /// `sample_descriptor`, the real loader returned 0 ("Sample is ok") with it.
    pub sample_descriptor: bool,
    /// Entries of the served pianos in the order of their first load; the position is the slot.
    pub pianos: Vec<u32>,
    pub calls: Vec<LibCall>,
    pub reads: u64,
    pub lookups: u64,
    pub served: u64,
    pub missed: u64,
}

/// Bytes of a library file as the loader reads them: the device header (`name`, type word) then
/// the backup bytes from their `CNSP` marker. ASSUMED: every other header byte is zero (the real
/// device header is not known; the loader accepted this); a real directory dump would confirm it.
pub fn device_image(npno: &[u8], name: &str) -> Vec<u8> {
    let mut head = vec![0u8; DEVICE_HEADER];
    let raw = name.as_bytes();
    let n = raw.len().min(0x20);
    head[..n].copy_from_slice(&raw[..n]);
    head[TYPE_OFFSET..TYPE_OFFSET + 4].copy_from_slice(&PIANO_TYPE_WORD.to_le_bytes());
    head.extend_from_slice(npno.get(BACKUP_CNSP_OFFSET..).unwrap_or(&[]));
    head
}

impl Library {
    /// Serves the piano `npno` as entry `entry`, in the slot it already has or the next one.
    /// `Err` when all [`DIR_SLOTS`] are taken.
    pub fn insert_piano(&mut self, entry: u32, npno: &[u8], name: &str) -> Result<usize, String> {
        let slot = match self.pianos.iter().position(|e| *e == entry) {
            Some(slot) => slot,
            None if self.pianos.len() < DIR_SLOTS => {
                self.pianos.push(entry);
                self.pianos.len() - 1
            }
            None => return Err(format!("more than {DIR_SLOTS} pianos in one library")),
        };
        self.files
            .insert(entry, device_image_in_slot(npno, name, slot));
        Ok(slot)
    }

    fn record(&mut self, call: LibCall) {
        if self.calls.len() < CALL_CAP {
            self.calls.push(call);
        }
        if call.ret == 0 {
            self.served += 1;
        } else {
            self.missed += 1;
        }
    }
}

impl Machine {
    /// Serve `lib` from now on; the two functions must carry `Hook::LibraryRead` /
    /// `Hook::LibraryLookup` (see [`Machine::install_library_hooks`]).
    pub fn set_library(&mut self, lib: Library) {
        self.library = Some(lib);
    }

    /// Hooks the file read and the directory lookup of the firmware at `read` and `lookup`.
    pub fn install_library_hooks(&mut self, read: u32, lookup: u32) {
        self.add_hook(read, super::Hook::LibraryRead);
        self.add_hook(lookup, super::Hook::LibraryLookup);
    }

    /// `0xC0094EA0(storage, entry, offset, buf, len)`: copies `len` bytes from `offset` (zero
    /// padded) to `buf`, returns 0, or 1 for an unknown entry.
    pub(crate) fn library_read(&mut self) {
        let args = [self.cpu.r[0], self.cpu.r[1], self.cpu.r[2], self.cpu.r[3]];
        let stack0 = self.read32(self.cpu.r[13]);
        let Some(mut lib) = self.library.take() else {
            return self.stub_return(1);
        };
        lib.reads += 1;
        let ret = match lib.files.get(&args[1]) {
            Some(data) => {
                let (off, len) = (args[2] as usize, stack0 as usize);
                let mut buf = vec![0u8; len.min(1 << 24)];
                let part = data.get(off.min(data.len())..).unwrap_or(&[]);
                let n = part.len().min(buf.len());
                buf[..n].copy_from_slice(&part[..n]);
                self.bus.mem.write_bytes(args[3], &buf);
                0
            }
            None => 1,
        };
        lib.record(LibCall {
            which: LibFn::Read,
            args,
            stack0,
            ret,
        });
        self.library = Some(lib);
        self.stub_return(ret);
    }

    /// `0xC0096264(storage, entry, out)`: fills the 24-byte descriptor head (`u16` volume from
    /// `[storage + 0xC]`, `u16` entry, two zero words, kind, size, zero), returns 0, or 1.
    pub(crate) fn library_lookup(&mut self) {
        let args = [self.cpu.r[0], self.cpu.r[1], self.cpu.r[2], self.cpu.r[3]];
        let Some(mut lib) = self.library.take() else {
            return self.stub_return(1);
        };
        lib.lookups += 1;
        let ret = match lib.files.get(&args[1]) {
            Some(data) => {
                let volume = self.read32(args[0].wrapping_add(0xC)) & 0xFFFF;
                let mut d = Vec::with_capacity(24);
                d.extend_from_slice(&(volume as u16).to_le_bytes());
                d.extend_from_slice(&(args[1] as u16).to_le_bytes());
                let len = data.len() as u32;
                let at4 = if lib.sample_descriptor { len } else { 0 };
                for w in [at4, 0, lib.kind, len, 0] {
                    d.extend_from_slice(&w.to_le_bytes());
                }
                self.bus.mem.write_bytes(args[2], &d);
                0
            }
            None => 1,
        };
        lib.record(LibCall {
            which: LibFn::Lookup,
            args,
            stack0: 0,
            ret,
        });
        self.library = Some(lib);
        self.stub_return(ret);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine_with(files: &[(u32, &[u8])]) -> Machine {
        let mut m = Machine::new();
        m.bus.mem.map(0x9000_0000, 0x1_0000);
        let mut lib = Library::default();
        for (e, d) in files {
            lib.files.insert(*e, d.to_vec());
        }
        m.set_library(lib);
        m.cpu.r[13] = 0x9000_8000;
        m.cpu.r[14] = 0xC000_0100;
        m
    }

    #[test]
    fn device_image_has_header_type_word_and_body_from_cnsp() {
        let mut npno = vec![0u8; 0x40];
        npno[0x2C..0x30].copy_from_slice(b"CNSP");
        let img = device_image(&npno, "Clav");
        assert_eq!(&img[..4], b"Clav");
        assert_eq!(
            &img[TYPE_OFFSET..TYPE_OFFSET + 4],
            &PIANO_TYPE_WORD.to_le_bytes()
        );
        assert_eq!(&img[DEVICE_HEADER..DEVICE_HEADER + 4], b"CNSP");
        assert_eq!(img.len(), DEVICE_HEADER + 0x40 - 0x2C);
        assert_eq!(device_image(&[1, 2], "x").len(), DEVICE_HEADER);
    }

    #[test]
    fn each_piano_gets_its_own_directory_index() {
        let mut lib = Library::default();
        assert_eq!(lib.insert_piano(1, &[0; 0x40], "a"), Ok(0));
        assert_eq!(lib.insert_piano(9, &[0; 0x40], "b"), Ok(1));
        assert_eq!(
            lib.insert_piano(1, &[0; 0x40], "a"),
            Ok(0),
            "a reload keeps it"
        );
        let index = |e: u32| u16::from_le_bytes([lib.files[&e][0xA4], lib.files[&e][0xA5]]);
        assert_eq!((index(1), index(9)), (0x6E6F, 0x5E6F));
        assert_eq!(
            lib.files[&1],
            device_image(&[0; 0x40], "a"),
            "slot 0 is unchanged"
        );
        for e in 2..7 {
            lib.insert_piano(e, &[], "c").unwrap();
        }
        assert!(lib.insert_piano(99, &[], "d").is_err());
    }

    #[test]
    fn read_copies_zero_padded_bytes_and_records_the_call() {
        let mut m = machine_with(&[(1, &[1, 2, 3, 4])]);
        m.write32(0x9000_8000, 6);
        m.cpu.r[..4].copy_from_slice(&[0x9000_0010, 1, 2, 0x9000_0100]);
        m.library_read();
        assert_eq!(m.cpu.r[0], 0);
        assert_eq!(m.cpu.r[15], 0xC000_0100);
        assert_eq!(
            (0..6)
                .map(|i| m.bus.mem.read8(0x9000_0100 + i))
                .collect::<Vec<_>>(),
            vec![3, 4, 0, 0, 0, 0]
        );
        let lib = m.library.as_ref().unwrap();
        assert_eq!((lib.reads, lib.served, lib.missed), (1, 1, 0));
        assert_eq!(lib.calls[0].stack0, 6);
    }

    #[test]
    fn unknown_entry_returns_one_for_both_functions() {
        let mut m = machine_with(&[(1, &[0])]);
        m.cpu.r[..4].copy_from_slice(&[0x9000_0010, 7, 0, 0x9000_0100]);
        m.library_read();
        assert_eq!(m.cpu.r[0], 1);
        m.cpu.r[..4].copy_from_slice(&[0x9000_0010, 7, 0x9000_0200, 0]);
        m.library_lookup();
        assert_eq!(m.cpu.r[0], 1);
        let lib = m.library.as_ref().unwrap();
        assert_eq!((lib.served, lib.missed, lib.lookups), (0, 2, 1));
    }

    #[test]
    fn lookup_writes_the_descriptor_head() {
        let mut m = machine_with(&[(1, &[0; 10])]);
        m.write32(0x9000_0010 + 0xC, 0x0001_0000 | 3);
        m.cpu.r[..3].copy_from_slice(&[0x9000_0010, 1, 0x9000_0200]);
        m.library_lookup();
        assert_eq!(m.cpu.r[0], 0);
        assert_eq!(m.read32(0x9000_0200), 3 | (1 << 16));
        assert_eq!(m.read32(0x9000_0200 + 0xC), 0);
        assert_eq!(m.read32(0x9000_0200 + 0x10), 10);
    }

    #[test]
    fn a_sample_descriptor_repeats_the_length_at_offset_four() {
        let mut m = machine_with(&[(1, &[0; 10])]);
        m.library.as_mut().unwrap().sample_descriptor = true;
        m.cpu.r[..3].copy_from_slice(&[0x9000_0010, 1, 0x9000_0200]);
        m.library_lookup();
        assert_eq!(m.read32(0x9000_0200 + 4), 10);
        assert_eq!(m.read32(0x9000_0200 + 0x10), 10);
    }

    #[test]
    fn without_a_library_both_return_one() {
        let mut m = Machine::new();
        m.cpu.r[14] = 0xC000_0100;
        m.library_read();
        assert_eq!(m.cpu.r[0], 1);
    }
}
