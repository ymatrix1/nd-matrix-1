//! The address map the firmware gives its MMU (bean `ns4-lla3`, `docs/research/arm-mmu-map.md`),
//! as a check on the harness, which maps any page on first access.
//!
//! VERIFIED: the ranges and access bits below = the translation table that OS v1.66 builds at
//! `0x8000_8000`, checked by `crates/nord-lle/tests/arm_mmu_map.rs` test
//! `the_firmware_maps_what_mmu_map_lists` (`NS4_LLE_DIR`). The
//! descriptor layout is the public ARM926EJ-S TRM (`DDI 0198E` s3.2).

/// Translation table base the firmware writes to CP15 c2.
pub const FIRMWARE_TTB: u32 = 0x8000_8000;

/// `(base, length)` of every range the firmware maps, ascending, all with `AP = 3` (read and
/// write in every mode). Everything else faults on the instrument.
pub const FIRMWARE_MAP: [(u32, u32); 8] = [
    (0x01C0_0000, 0x0040_0000), // on-chip peripherals
    (0x6000_0000, 0x0000_8000), // EMIFA CS2
    (0x6200_0000, 0x0000_8000), // EMIFA CS3
    (0x6800_0000, 0x0000_1000), // EMIFA registers
    (0x8000_0000, 0x0002_0000), // on-chip SRAM
    (0xB000_0000, 0x0000_1000), // EMIFB registers
    (0xC000_0000, 0x0200_0000), // SDRAM
    (0xFFFE_E000, 0x0000_4000), // AINTC, then the exception vectors
];

/// Whether `addr` lies in a range of [`FIRMWARE_MAP`].
pub fn in_firmware_map(addr: u32) -> bool {
    FIRMWARE_MAP
        .iter()
        .any(|&(base, len)| addr >= base && addr - base < len)
}

/// One mapped block of a translation table walk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mapping {
    pub base: u32,
    pub len: u32,
    /// Access permission bits of the descriptor (for small pages, of all four subpages).
    pub ap: u8,
}

/// Walks the first and second level tables at `ttb` and returns every block that grants any
/// access (`AP != 0`), adjacent blocks of equal access merged. With CP15 `S = R = 0`, `AP = 0`
/// means no access.
pub fn walk(ttb: u32, mut read32: impl FnMut(u32) -> u32) -> Vec<Mapping> {
    let mut out: Vec<Mapping> = Vec::new();
    let mut push = |base: u32, len: u32, ap: u8| {
        if ap == 0 {
            return;
        }
        match out.last_mut() {
            Some(m) if m.ap == ap && m.base.wrapping_add(m.len) == base => m.len += len,
            _ => out.push(Mapping { base, len, ap }),
        }
    };
    for i in 0..4096u32 {
        let l1 = read32(ttb + 4 * i);
        let va = i << 20;
        match l1 & 3 {
            2 => push(va, 0x10_0000, (l1 >> 10 & 3) as u8),
            1 => {
                let table = l1 & 0xFFFF_FC00;
                for j in 0..256u32 {
                    let l2 = read32(table + 4 * j);
                    // 1: large page (64 KiB, the entry repeated 16 times), 2: small page
                    if matches!(l2 & 3, 1 | 2) {
                        let sub = [4, 6, 8, 10].map(|s| (l2 >> s & 3) as u8);
                        let ap = if sub == [sub[0]; 4] { sub[0] } else { 0xFF };
                        push(va + (j << 12), 0x1000, ap);
                    }
                }
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn the_map_is_ascending_and_covers_its_ends() {
        assert!(in_firmware_map(0xC1FF_FFFF) && in_firmware_map(0x01C0_0000));
        assert!(!in_firmware_map(0) && !in_firmware_map(0xC200_0000));
        assert!(FIRMWARE_MAP.windows(2).all(|w| w[0].0 < w[1].0));
    }

    #[test]
    fn large_page_entries_cover_four_kib_each() {
        let mut t = HashMap::new();
        t.insert(0x4000, 0x8000u32 | 1);
        for j in 0..16u32 {
            t.insert(0x8000 + 4 * j, 0x1234_0FF1);
        }
        let got = walk(0x4000, |a| *t.get(&a).unwrap_or(&0));
        assert_eq!(
            got,
            [Mapping {
                base: 0,
                len: 0x1_0000,
                ap: 3
            }]
        );
    }

    #[test]
    fn a_walk_reads_sections_and_small_pages_and_skips_no_access() {
        let mut t = HashMap::new();
        t.insert(0x4000 + 4, 0x0010_0C02u32); // section at 1 MiB, AP 3
        t.insert(0x4000 + 4 * 2, 0x0020_0C02u32); // the next one merges
        t.insert(0x4000 + 4 * 3, 0x0030_0002u32); // AP 0: no access
        t.insert(0x4000 + 4 * 5, 0x8000u32 | 1); // coarse table
        t.insert(0x8000 + 4 * 2, 0x1234_5FF2u32); // small page, AP 3 on all subpages
        let got = walk(0x4000, |a| *t.get(&a).unwrap_or(&0));
        assert_eq!(
            got,
            [
                Mapping {
                    base: 0x10_0000,
                    len: 0x20_0000,
                    ap: 3
                },
                Mapping {
                    base: 0x50_2000,
                    len: 0x1000,
                    ap: 3
                },
            ]
        );
    }
}
