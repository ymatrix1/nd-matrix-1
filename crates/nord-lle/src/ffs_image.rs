//! Run-time builder of a flash image the ARM's own file system mounts
//! (`docs/research/ffs-mount.md`). Content is generated in memory (D20, D128): a
//! [`synthetic_file`] or caller supplied bytes, never vendor data in git.
//!
//! Format (ARM block layer `0xC0051094`, check `0xC0096500`, lookup `0xC0096264`; each row has a
//! test here or in `tests/sy_flash_*.rs`, `tests/ffs_mount_smp.rs`):
//!
//! | Item | Value | Tag |
//! |---|---|---|
//! | block | `block_words` flash halfwords; header of `data_at` halfwords, data after it | VERIFIED (boot object dump: SY `0x10000` / `0xFF80` bytes, SMP `0x20000` / `0x1FF00`; `tests/ffs_mount_sy.rs`, `ffs_mount_smp.rs`) |
//! | header | halfword 0 = file id `h0`, halfword 1 = sequence `h1`, both 16 bit and **byte swapped** in the array | VERIFIED (`sy_flash_mount.rs`; a file of more than 256 blocks mounts in `ffs_mount_smp.rs`) |
//! | sequence | the first block of a file has `h1 = 0`, the next `1, 2, ...`; blocks sort by `h0 << 16 or h1` | VERIFIED (`tests/sy_flash_ffs.rs`, `ffs_mount_smp.rs`) |
//! | stream head | file length (u32 LE), then zero words: **two on the SY (12 bytes), three on the SMP (16 bytes)**, then the file; big endian halfwords from `data_at` of each block | VERIFIED: the boot's own requests read 16 bytes at the SMP data start and the file from `+0x10`, the SY file from `+12`; `tests/ffs_mount_smp.rs`. What the extra SMP word holds is not known (zero is accepted) |
//! | checksum | `0xC0097B04` is a byte sum over sector reads, no CRC; the mount only runs the DSP job go word | VERIFIED (the go word, `sy_flash_mount.rs`); ASSUMED (listing reading): the byte sum without CRC |
//!
//! Checks: `a_two_block_smp_file_mounts_once_the_smp_service_and_go_word_are_answered`,
//! `a_laid_out_sample_is_mounted_by_the_boot_and_known_to_the_sample_manager`.
use nord_arm::machine::flash_dev::FlashDevice;
use nord_arm::machine::library::device_image;

/// Geometry of one flash block table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geometry {
    /// Flash halfwords per block (the erase block stride of the ARM scan).
    pub block_words: u32,
    /// First data halfword of a block (header length in halfwords).
    pub data_at: u32,
    /// Data bytes per block (`[device + 0x14]`).
    pub data_bytes: usize,
    /// Bytes of the stream head in front of the file: the length word, then zero words.
    pub head_bytes: usize,
}

/// SY chip. VERIFIED: object dump `0x901B6510` (`0x10000`, `0xFF80`), scan stride `0x8000` words.
/// Check: `a_laid_out_sample_is_mounted_by_the_boot_and_known_to_the_sample_manager`.
pub const SY: Geometry = Geometry {
    block_words: 0x8000,
    data_at: 0x40,
    data_bytes: 0xFF80,
    head_bytes: 12,
};
/// SMP chip. VERIFIED: object dump `0x9018C150` (`0x20000`, `0x1FF00`), scan stride `0x10000` words.
/// Check: `a_two_block_smp_file_mounts_once_the_smp_service_and_go_word_are_answered`.
pub const SMP: Geometry = Geometry {
    block_words: 0x1_0000,
    data_at: 0x80,
    data_bytes: 0x1_FF00,
    head_bytes: 16,
};
/// First block of the second SMP block table (the volume 1 manager's device), in [`SMP`] block
/// units: flash word `0x3F20_0000`. VERIFIED: the boot's SMP directory entry 8080 is `0x3F200080`
/// (`docs/research/golden-audio.md` s21); base and both ends by run (`tests/ffs_mount_smp.rs`,
/// OS v1.66 and v1.68).
/// Checks: `a_file_in_the_second_smp_region_is_mounted_on_volume_1`,
/// `the_second_smp_region_is_112_blocks_long`.
pub const SMP_REGION1_FIRST: u32 = 0x3F20;
/// Blocks of that table. VERIFIED: object dump after the boot (`golden-audio.md`), and a block laid
/// out one past the end is not mounted (`tests/ffs_mount_smp.rs`).
/// Check: `the_second_smp_region_is_112_blocks_long`.
pub const SMP_REGION1_BLOCKS: u32 = 112;
/// Piano file version the OS v1.66 validator accepts. VERIFIED: the local factory piano head has
/// `0x0464` (big endian) at body offsets 4, `0x16` and `0x61C`; a body with only these three
/// halfwords set (rest zero) gives slot state 0 ("Piano is ok", `tests/ffs_piano_valid.rs`), one
/// with only offset 4 gives state 1 ("Unsupported version", probe). Written, never read from a file.
/// Check: `a_piano_with_the_version_halfwords_is_ok_and_the_select_reaches_the_activation`.
pub const PIANO_VERSION: u16 = 0x0464;
/// Body offsets (from `CNSP`) holding [`PIANO_VERSION`]. See the constant above for the check.
const VERSION_AT: [usize; 3] = [4, 0x16, 0x61C];

/// A synthetic piano library file the firmware's own validator accepts: name `name` (must end in
/// `.npno`), `CNSP`, the version halfwords, zeros to `body_len` (at least `0x700`). Lay it out with
/// [`lay_out`] on [`SMP`]. The body is not a real piano: the sample tables are empty.
pub fn piano_file(name: &str, body_len: usize) -> Vec<u8> {
    let mut body = vec![0u8; 0x2C];
    body.extend_from_slice(b"CNSP");
    body.resize(0x2C + body_len.max(0x700), 0);
    for k in VERSION_AT {
        body[0x2C + k..0x2C + k + 2].copy_from_slice(&PIANO_VERSION.to_be_bytes());
    }
    device_image(&body, name)
}

/// Deterministic synthetic bytes (xorshift32 of `seed`), the stand-in for vendor files.
pub fn synthetic_file(len: usize, seed: u32) -> Vec<u8> {
    let mut x = seed | 1;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x >> 8) as u8
        })
        .collect()
}

/// Header of block `b`: `(id, seq)` as the ARM reads them (the array holds them byte swapped).
pub fn header(d: &mut FlashDevice, g: Geometry, b: u32, id: u32, seq: u32) {
    let swapped = |v: u32| u32::from((v as u16).swap_bytes());
    d.array.insert(b * g.block_words, swapped(id));
    d.array.insert(b * g.block_words + 1, swapped(seq));
}

/// Blocks needed for a file of `len` bytes.
pub fn blocks_for(g: Geometry, len: usize) -> u32 {
    (len + g.head_bytes).div_ceil(g.data_bytes) as u32
}

/// Lays `file` out as blocks from `first` keyed `(id, 0..)`. Returns the block count.
pub fn lay_out(d: &mut FlashDevice, g: Geometry, first: u32, id: u32, file: &[u8]) -> u32 {
    let mut stream = Vec::with_capacity(file.len() + g.head_bytes);
    stream.extend_from_slice(&(file.len() as u32).to_le_bytes());
    stream.resize(g.head_bytes, 0);
    stream.extend_from_slice(file);
    let blocks = blocks_for(g, file.len());
    for b in 0..blocks {
        header(d, g, first + b, id, b);
        let lo = b as usize * g.data_bytes;
        let part = &stream[lo..stream.len().min(lo + g.data_bytes)];
        for (i, c) in part.chunks(2).enumerate() {
            let hw = (u32::from(c[0]) << 8) | u32::from(*c.get(1).unwrap_or(&0));
            d.array
                .insert((first + b) * g.block_words + g.data_at + i as u32, hw);
        }
    }
    blocks
}

/// First instruction words of the three FFS entry points the format notes rely on. VERIFIED: OS
/// v1.66 `bank0_CODE.bin` at `0xC0096264`, `0xC00507A4`, `0xC0050524` (test
/// `tests/ffs_mount_smp.rs::the_ffs_entry_points_are_found_by_their_code_signature`).
pub const SIGNATURES: [(&str, [u32; 4]); 3] = [
    (
        "file lookup",
        [0xE92D_4FF0, 0xE1A0_6001, 0xE24D_DF45, 0xE590_1060],
    ),
    (
        "record search",
        [0xE591_302C, 0xE92D_43F0, 0xE591_6014, 0xE593_7000],
    ),
    (
        "block re-class",
        [0xE92D_4FF0, 0xE1A0_5000, 0xE590_0020, 0xE24D_D014],
    ),
];

/// Addresses in `code` (a little endian image loaded at `base`) where the four words `sig` start.
pub fn locate(code: &[u8], base: u32, sig: &[u32; 4]) -> Vec<u32> {
    let word = |i: usize| u32::from_le_bytes(code[i..i + 4].try_into().unwrap());
    let mut out = Vec::new();
    let mut i = 0;
    while i + 16 <= code.len() {
        if (0..4).all(|k| word(i + 4 * k) == sig[k]) {
            out.push(base + i as u32);
        }
        i += 4;
    }
    out
}

/// Fails loudly when an entry point is missing or ambiguous, so another OS version is reported as
/// such instead of being mounted with wrong addresses. `Ok` carries the three addresses in
/// [`SIGNATURES`] order.
pub fn locate_all(code: &[u8], base: u32) -> Result<[u32; 3], String> {
    let mut out = [0u32; 3];
    for (slot, (name, sig)) in out.iter_mut().zip(SIGNATURES.iter()) {
        match locate(code, base, sig)[..] {
            [a] => *slot = a,
            ref v => {
                return Err(format!(
                    "FFS {name}: signature found {} times ({v:x?}); this OS version needs its \
                     addresses re-derived (docs/research/ffs-mount.md)",
                    v.len()
                ))
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_arm::machine::library::DEVICE_HEADER;

    #[test]
    fn the_synthetic_file_is_deterministic_and_seeded() {
        assert_eq!(synthetic_file(64, 7), synthetic_file(64, 7));
        assert_ne!(synthetic_file(64, 7), synthetic_file(64, 8));
        assert_eq!(synthetic_file(5, 1).len(), 5);
    }

    #[test]
    fn a_file_is_laid_out_with_swapped_headers_and_a_length_prefix() {
        let mut d = FlashDevice::sy();
        let file = synthetic_file(0x10000, 3);
        assert_eq!(lay_out(&mut d, SY, 3, 5, &file), 2);
        assert_eq!(d.array[&(3 * 0x8000)], 5 << 8);
        assert_eq!(d.array[&(3 * 0x8000 + 1)], 0);
        assert_eq!(d.array[&(4 * 0x8000 + 1)], 1 << 8);
        // stream bytes 0..4 = length 0x10000 little endian: `00 00 01 00`
        assert_eq!(d.array[&(3 * 0x8000 + 0x40)], 0x0000);
        assert_eq!(d.array[&(3 * 0x8000 + 0x41)], 0x0100);
        // first file byte pair is halfword 6 of the stream
        let hw = (u32::from(file[0]) << 8) | u32::from(file[1]);
        assert_eq!(d.array[&(3 * 0x8000 + 0x40 + 6)], hw);
    }

    #[test]
    fn header_halfwords_are_byte_swapped_past_255() {
        let mut d = FlashDevice::smp();
        header(&mut d, SMP, 300, 0x0102, 0x012C);
        assert_eq!(d.array[&(300 * 0x1_0000)], 0x0201);
        assert_eq!(d.array[&(300 * 0x1_0000 + 1)], 0x2C01);
    }

    #[test]
    fn the_piano_file_has_name_cnsp_and_three_version_halfwords() {
        let img = piano_file("Synth Piano.npno", 0x40);
        assert_eq!(&img[..16], b"Synth Piano.npno");
        let body = DEVICE_HEADER;
        assert_eq!(&img[body..body + 4], b"CNSP");
        for k in VERSION_AT {
            assert_eq!(&img[body + k..body + k + 2], &[0x04, 0x64]);
        }
        assert_eq!(img.len(), body + 0x700, "at least 0x700 body bytes");
        assert_eq!(piano_file("x", 0x2000).len(), body + 0x2000);
    }

    fn image_with(at: usize, sig: &[u32; 4]) -> Vec<u8> {
        let mut c = vec![0u8; 256];
        for (k, w) in sig.iter().enumerate() {
            c[at + 4 * k..at + 4 * k + 4].copy_from_slice(&w.to_le_bytes());
        }
        c
    }

    #[test]
    fn a_signature_is_located_and_a_mismatch_fails_loudly() {
        let c = image_with(64, &SIGNATURES[0].1);
        assert_eq!(locate(&c, 0xC000_0000, &SIGNATURES[0].1), vec![0xC000_0040]);
        let e = locate_all(&c, 0xC000_0000).unwrap_err();
        assert!(
            e.contains("record search") && e.contains("re-derived"),
            "{e}"
        );
    }

    #[test]
    fn smp_geometry_uses_its_own_stride_and_header_length() {
        let mut d = FlashDevice::smp();
        assert_eq!(lay_out(&mut d, SMP, 2, 9, &[1, 2, 3, 4]), 1);
        assert_eq!(d.array[&0x2_0000], 9 << 8);
        assert_eq!(d.array[&(0x2_0000 + 0x80 + 8)], 0x0102);
        assert_eq!(blocks_for(SMP, 0x1_FF00), 2);
        assert_eq!(blocks_for(SY, 0xFF80 - SY.head_bytes), 1);
        assert_eq!((SY.head_bytes, SMP.head_bytes), (12, 16));
        assert_eq!(SMP_REGION1_FIRST * SMP.block_words, 0x3F20_0000);
    }
}
