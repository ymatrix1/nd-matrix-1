//! The firmware's translation table against `nord_arm::machine::mmu_map` (bean `ns4-lla3`).
//! Local data only: `NS4_LLE_DIR` with the layout of `nord_lle::load`.

use nord_arm::machine::mmu_map::{in_firmware_map, walk, Mapping, FIRMWARE_MAP, FIRMWARE_TTB};
use nord_lle::arm::{Arm0, ArmHost};

/// Regions the harness maps for itself (`machine/boot.rs` `load_firmware`, `guard_null_calls`,
/// the bump heap), `(from, to)` inclusive. Not part of the instrument's map.
const HARNESS: [(u32, u32); 6] = [
    (0x0000_0000, 0x0000_FFFF), // null call guard
    (0x6FFF_0000, 0x701F_FFFF), // stack and return sentinel
    (0x8002_0000, 0x800F_FFFF), // SRAM premapped past the real 128 KiB
    (0x9000_0000, 0x9FFF_FFFF), // `operator new` stand-in heap
    (0xA000_0000, 0xA001_FFFF), // fake comm objects
    (0xFFFF_2000, 0xFFFF_FFFF), // rest of the high page
];

/// `MRC p15, 0, Rd, c0, c0, op2` in the ARM state encoding, any condition and `Rd`.
fn reads_cp15_id(word: u32) -> bool {
    word & 0x0FFF_0FDF == 0x0E10_0F10
}

#[test]
fn the_cp15_id_pattern_matches_the_two_identification_reads_only() {
    assert!(reads_cp15_id(0xEE10_0F10) && reads_cp15_id(0xEE10_1F30));
    assert!(!reads_cp15_id(0xEE11_0F10)); // c1
    assert!(!reads_cp15_id(0xEE00_0F10)); // a write
}

#[test]
fn the_firmware_maps_what_mmu_map_lists() {
    let Some(d) = std::env::var_os("NS4_LLE_DIR").map(std::path::PathBuf::from) else {
        nord_testskip::skip("NS4_LLE_DIR is not set (local files, never in git)");
        return;
    };
    let code = std::fs::read(d.join("arm/bank0_CODE.bin")).unwrap();
    let sram = std::fs::read(d.join("arm/bank0_SRAM.bin")).unwrap();
    let eeprom = std::fs::read(d.join("arm/eeprom.bin")).ok();
    // ARM926EJ-S ID and cache type: the constants in `cpu/` are never read
    let reads = code
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|w| reads_cp15_id(u32::from_le_bytes(**w)))
        .count();
    assert_eq!(
        reads, 0,
        "the firmware reads a CP15 identification register"
    );
    let mut a = Arm0::boot(&code, &sram, eeprom.as_deref()).unwrap();
    let mut got = walk(FIRMWARE_TTB, |x| a.machine.read32(x));
    got.sort_by_key(|m| m.base);
    let want: Vec<Mapping> = FIRMWARE_MAP
        .iter()
        .map(|&(base, len)| Mapping { base, len, ap: 3 })
        .collect();
    assert_eq!(got, want);
    // a second of ticks with a key in it, then every page the harness holds
    for t in 0..24_000 {
        match t {
            12_000 => a.midi(&[0x90, 60, 100]),
            18_000 => a.midi(&[0x80, 60, 0]),
            _ => {}
        }
        a.tick().unwrap();
    }
    assert_eq!(walk(FIRMWARE_TTB, |x| a.machine.read32(x)), got);
    let stray: Vec<String> = (a.machine.bus.mem.mapped_pages().into_iter())
        .filter(|&p| !in_firmware_map(p))
        .filter(|&p| !HARNESS.iter().any(|&(from, to)| (from..=to).contains(&p)))
        .map(|p| format!("{p:#010x}"))
        .collect();
    assert!(
        stray.is_empty(),
        "accesses the instrument would fault on: {stray:?}"
    );
}
