//! The booted ARM picks an Electric piano's own Timbre mode once the directory shows it the bound
//! sound, and takes the stored Dyn Comp (`nord_lle::piano_redeliver`). Needs the v1.66 ARM images and the factory bank (local, D20).

use nord_arm::machine::idle::IdleStats;
use nord_arm::machine::{Machine, Stop};
use nord_core::cbin::Ns4BackupArchive;
use nord_lle::piano_redeliver::{
    piano_store, redeliver, value_cell, DIRECTORY, DIR_BEGIN, DIR_END, EDIT_DYN_COMP, EDIT_KEQ,
    REGISTRY_GLOBAL,
};
use nord_lle::sound_bind::{bind_library, bind_library_for_layer, PianoLayer};

/// The layer's settings object `[core + 0x390]` and its stored Timbre mode (`tools/arm_piano_timbre.py`).
const SETTINGS: u32 = 0x390;
const STORED_MODE: u32 = 0x5C;
/// The core's Dyn Comp byte: 1 Off, 2 to 4 for Dyn Comp 1 to 3 (`piano-dyncomp-soft-release.md`).
const DYN_COMP: u32 = 0x20;

#[test]
fn the_firmware_picks_the_electric_family_for_a_bound_electric_piano() {
    let (Ok(code), Ok(sram)) = (
        std::env::var("NS4_ARM_CODE_166"),
        std::env::var("NS4_ARM_SRAM_166"),
    ) else {
        nord_testskip::skip(format_args!("NS4_ARM_CODE_166 / NS4_ARM_SRAM_166 not set"));
        return;
    };
    let bank = std::env::var_os("NS4_FACTORY_BACKUP").map_or_else(
        || {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../.reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b")
        },
        std::path::PathBuf::from,
    );
    let Ok(archive) = Ns4BackupArchive::open(&bank) else {
        nord_testskip::skip(format_args!("factory bank not found"));
        return;
    };
    let (code, sram) = (std::fs::read(code).unwrap(), std::fs::read(sram).unwrap());
    let mut m = Machine::new();
    m.prepare_system(&code, &sram).expect("prepare_system");
    let (_, _, stop) = m.boot_system(1_500_000_000, &mut IdleStats::default());
    assert_eq!(stop, Stop::StopPc);
    // A factory Electric piano (file class 2, major version 6).
    let mut file = std::fs::File::open(&bank).unwrap();
    let npno = archive
        .read_entry(&mut file, "Piano/Electric/EP8 Nefertiti XL 6.2.npno")
        .expect("piano in the bank");
    let bound = bind_library(&mut m, &npno, 1, 0).expect("bind_library");
    assert_ne!(bound.bound, 0, "the sound binds");

    let store = piano_store(&mut m, 0).expect("piano layer A");
    let keq = value_cell(&mut m, store, EDIT_KEQ).expect("kEq cell");
    m.write32(keq, 1); // Soft
    let comp = value_cell(&mut m, store, EDIT_DYN_COMP).expect("Dyn Comp cell");
    m.write32(comp, 1);
    let registry = m.read32(REGISTRY_GLOBAL);
    let object = m.read32(registry);
    let directory = m.read32(object + DIRECTORY);
    let before = (
        m.read32(directory + DIR_BEGIN),
        m.read32(directory + DIR_END),
    );
    assert_eq!(redeliver(&mut m, PianoLayer::A, bound.bound), Ok(true));
    let settings = m.read32(bound.core + SETTINGS);
    assert_eq!(m.read32(settings + STORED_MODE), 0x13, "Electric Soft");
    assert_eq!(m.read32(bound.core + DYN_COMP) & 0xFF, 2, "Dyn Comp 1");
    let after = (
        m.read32(directory + DIR_BEGIN),
        m.read32(directory + DIR_END),
    );
    assert_eq!(after, before, "the directory is put back");

    // Layer B: the second piano client and its own core, with Mid.
    let second =
        bind_library_for_layer(&mut m, &npno, 1, 0, PianoLayer::B, 0, true).expect("bind layer B");
    assert_ne!(second.bound, 0, "the sound binds on layer B");
    let store_b = piano_store(&mut m, 1).expect("piano layer B");
    let keq_b = value_cell(&mut m, store_b, EDIT_KEQ).expect("kEq cell");
    m.write32(keq_b, 2); // Mid
    assert_eq!(redeliver(&mut m, PianoLayer::B, second.bound), Ok(true));
    let settings_b = m.read32(second.core + SETTINGS);
    assert_eq!(
        m.read32(settings_b + STORED_MODE),
        0x14,
        "Electric Mid on B"
    );
    assert_eq!(m.read32(settings + STORED_MODE), 0x13, "A is left alone");
}
