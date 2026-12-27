//! Panel buttons, OLED mirror and program store on the user's own firmware images. Returns early
//! when `target/fw_unpacked` (or `NS4_FW_DIR`) is absent. Frames are firmware output: they are
//! written only when `NS4_OLED_OUT` names a local directory (keep it under `target/`).
//!
//! In the `VERIFIED` comments below the claim is what the assertions read; code addresses and pcs
//! that no assertion reads are context from listings, not verified by the test.

use nord_core::cbin::{Ns4BackupArchive, SlotIndex};
use nord_core::lle_io::telemetry::OLED_BYTES;
use nord_core::lle_io::PanelEvent;
use nord_lle::arm::{Arm0, ArmHost};
use nord_lle::{display, program_store};
use std::path::PathBuf;

type Frames = [[u8; OLED_BYTES]; 2];

#[track_caller]
fn images() -> Option<(Vec<u8>, Vec<u8>)> {
    let dir = std::env::var("NS4_FW_DIR").map_or_else(
        |_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/fw_unpacked"),
        PathBuf::from,
    );
    let read = |n: &str| std::fs::read(dir.join(n)).ok();
    let images = read("bank0_CODE.bin").zip(read("bank0_SRAM.bin"));
    if images.is_none() {
        nord_testskip::skip("needs bank0_CODE.bin and bank0_SRAM.bin (NS4_FW_DIR)");
    }
    images
}

fn factory_backup() -> PathBuf {
    std::env::var("NS4_FACTORY_BACKUP").map_or_else(
        |_| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../.reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b")
        },
        PathBuf::from,
    )
}

fn run(arm: &mut Arm0, ticks: u32) {
    for _ in 0..ticks {
        arm.tick().expect("ARM0 runs");
    }
}

fn frames(arm: &Arm0) -> Frames {
    let mut f = [[0; OLED_BYTES]; 2];
    assert!(arm.oled(&mut f), "the mirror is installed");
    f
}

/// Display 0 rows 16 to 31 (pages 2 and 3): the program name, drawn at y = 18 in the 13 px font
/// (`docs/research/arm-oled-render.md` s9).
fn name_line(f: &Frames) -> &[u8] {
    &f[0][2 * 128..4 * 128]
}

fn outside_name_line(f: &Frames) -> (&[u8], &[u8], &[u8]) {
    (&f[0][..2 * 128], &f[0][4 * 128..], &f[1])
}

fn dump(name: &str, f: &Frames) {
    let Ok(dir) = std::env::var("NS4_OLED_OUT") else {
        return;
    };
    for (i, frame) in f.iter().enumerate() {
        let mut pbm = b"P4\n128 64\n".to_vec();
        for y in 0..64 {
            let mut row = [0u8; 16];
            for x in 0..128 {
                row[x / 8] |= ((frame[y / 8 * 128 + x] >> (y % 8)) & 1) << (7 - x % 8);
            }
            pbm.extend_from_slice(&row);
        }
        std::fs::write(PathBuf::from(&dir).join(format!("{name}_{i}.pbm")), pbm).unwrap();
    }
}

fn key(arm: &mut Arm0, id: u8, pressed: bool) {
    assert!(arm.panel(PanelEvent::Key { id, pressed }));
}

fn boot(code: &[u8], sram: &[u8], eeprom: Option<&[u8]>) -> Arm0 {
    let mut arm = Arm0::boot_with(code, sram, eeprom, |m| {
        assert!(display::install(m), "known OS");
    })
    .expect("boot");
    run(&mut arm, 6000);
    arm
}

#[test]
fn the_firmware_draws_the_home_screen_and_buttons_change_it() {
    let Some((code, sram)) = images() else {
        return;
    };
    let mut arm = boot(&code, &sram, None);
    let home = frames(&arm);
    dump("home", &home);
    assert!(home[0].iter().any(|&b| b != 0), "display 0 is drawn");

    key(&mut arm, 17, true);
    key(&mut arm, 17, false);
    run(&mut arm, 600);
    let transpose = frames(&arm);
    dump("transpose", &transpose);
    assert_ne!(transpose[0], home[0], "Transpose changes the screen");
}

#[test]
fn a_stored_program_name_reaches_the_home_screen() {
    let Some((code, sram)) = images() else {
        return;
    };
    let Ok(template) = std::env::var("NS4_STORE_TEMPLATE") else {
        nord_testskip::skip("NS4_STORE_TEMPLATE unset");
        return;
    };
    let template = std::fs::read(template).expect("template");
    let stored = frames(&boot(&code, &sram, Some(&template)));
    dump("template", &stored);
    let backup = factory_backup();
    if !backup.exists() {
        nord_testskip::skip("factory bank not found (.reference/ or NS4_FACTORY_BACKUP)");
        return;
    }
    let archive = Ns4BackupArchive::open(&backup).unwrap();
    let slots = SlotIndex::read_file(&backup).unwrap();
    for (bank, location) in [(0, 0), (0, 1), (0, 8)] {
        let image = program_store::from_backup(&template, &backup, bank, location).unwrap();
        let name = program_store::stored_name(&image).unwrap();
        let new = frames(&boot(&code, &sram, Some(&image)));
        println!("bank {bank} location {location}: {name}");
        dump(&format!("factory_{bank}_{location}"), &new);
        // the control: the same program under another name differs in the name line only
        let entry = slots.program_at(bank, location).expect("program");
        let bytes = archive.read_entry_from_file(&backup, entry).unwrap();
        let control = program_store::with_program(&template, "Lle Control", &bytes).unwrap();
        let other = frames(&boot(&code, &sram, Some(&control)));
        assert_ne!(name_line(&new), name_line(&other), "{name}");
        assert_eq!(outside_name_line(&new), outside_name_line(&other), "{name}");
        assert_ne!(name_line(&new), name_line(&stored), "{name}");
    }
}

#[test]
fn several_stored_programs_are_found_in_record_order() {
    // VERIFIED (this test, run, OS v1.66; local template only): records with file ids 1 to 73 come
    // up as slots 0 to 72. After a MIDI Program Change the name line equals the one of a store
    // that holds only that name.
    let Some((code, sram)) = images() else {
        return;
    };
    let Ok(template) = std::env::var("NS4_STORE_TEMPLATE") else {
        nord_testskip::skip("NS4_STORE_TEMPLATE unset");
        return;
    };
    let template = std::fs::read(template).expect("template");
    let backup = factory_backup();
    if !backup.exists() {
        nord_testskip::skip("factory bank not found (.reference/ or NS4_FACTORY_BACKUP)");
        return;
    }
    let archive = Ns4BackupArchive::open(&backup).unwrap();
    let slots = SlotIndex::read_file(&backup).unwrap();
    let entry = slots.program_at(0, 0).expect("program");
    let bytes = archive.read_entry_from_file(&backup, entry).unwrap();
    let names: Vec<String> = (0..program_store::MAX_PROGRAMS)
        .map(|k| format!("Slot number {k}"))
        .collect();
    let programs: Vec<(&str, &[u8])> = names
        .iter()
        .map(|n| (n.as_str(), bytes.as_slice()))
        .collect();
    let image = program_store::with_programs(&template, &programs).unwrap();
    for k in [1usize, 2, 9, 72] {
        let mut arm = boot(&code, &sram, Some(&image));
        arm.midi(&[0xC0, k as u8]);
        run(&mut arm, 1500);
        let one = program_store::with_program(&template, &names[k], &bytes).unwrap();
        let alone = frames(&boot(&code, &sram, Some(&one)));
        dump(&format!("slot_{k}"), &frames(&arm));
        dump(&format!("alone_{k}"), &alone);
        assert_eq!(name_line(&frames(&arm)), name_line(&alone), "slot {k}");
    }
}
