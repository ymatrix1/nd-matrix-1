//! Analog inputs on the user's own firmware images. Returns early when `target/fw_unpacked` (or
//! `NS4_FW_DIR`) is absent; the wheel check also needs `NS4_STORE_TEMPLATE` and the factory backup.

use nord_core::lle_io::PanelEvent;
use nord_lle::arm::{Arm0, ArmHost};
use nord_lle::{panel_analog, program_store};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// `(path, comm, address)` to the last value sent.
type Words = BTreeMap<(u8, u8, u32), u32>;

fn root(p: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(p)
}

#[track_caller]
fn images() -> Option<(Vec<u8>, Vec<u8>)> {
    let dir =
        std::env::var("NS4_FW_DIR").map_or_else(|_| root("target/fw_unpacked"), PathBuf::from);
    let read = |n: &str| std::fs::read(dir.join(n)).ok();
    let images = read("bank0_CODE.bin").zip(read("bank0_SRAM.bin"));
    if images.is_none() {
        nord_testskip::skip("needs bank0_CODE.bin and bank0_SRAM.bin (NS4_FW_DIR)");
    }
    images
}

fn run(arm: &mut Arm0, ticks: u32) -> Words {
    let mut out = Vec::new();
    for _ in 0..ticks {
        arm.tick().expect("ARM0 runs");
        arm.take_messages(&mut out);
    }
    out.iter()
        .map(|m| ((m.path, m.comm, m.word1), m.word2))
        .collect()
}

fn turn(arm: &mut Arm0, id: u16, raw: u8) {
    let value = u16::from(raw) << 8;
    assert!(arm.panel(PanelEvent::Analog { id, value }));
}

#[test]
fn master_level_is_the_square_of_the_seven_bit_sample() {
    let Some((code, sram)) = images() else {
        return;
    };
    let mut arm = Arm0::boot(&code, &sram, None).expect("boot");
    run(&mut arm, 600);
    // the FX core 1 master word DM(0xB6518), as the ARM addresses it (tools/arm_master_level.py)
    let word = (2, 0, 0x282D_9460);
    for raw in [200u8, 100, 255, 40, 0] {
        turn(&mut arm, panel_analog::MASTER_LEVEL, raw);
        let sent = run(&mut arm, 100)[&word];
        let v = f32::from(raw >> 1) / 127.0;
        assert!((f32::from_bits(sent) - v * v).abs() < 1e-6, "raw {raw}");
        // the boot-log stand-in sends the same message, bit for bit
        let stand_in = nord_lle::load::master_volume_message(raw >> 1);
        assert_eq!((stand_in.path, stand_in.comm, stand_in.word1), word);
        assert_eq!(stand_in.word2, sent, "raw {raw}");
    }
}

/// The FX core 1 master word `DM(0xB6518)` as the ARM addresses it (`tools/arm_master_level.py`).
const MASTER_WORD: (u8, u8, u32) = (2, 0, 0x282D_9460);

#[test]
fn a_one_step_sweep_sends_the_current_sample_at_least_every_third_step() {
    let Some((code, sram)) = images() else {
        return;
    };
    let mut arm = Arm0::boot(&code, &sram, None).expect("boot");
    run(&mut arm, 600);
    for up in [true, false] {
        let mut sent = Vec::new();
        for step in 0..=255u8 {
            let raw = if up { step } else { 255 - step };
            turn(&mut arm, panel_analog::MASTER_LEVEL, raw);
            if let Some(&word) = run(&mut arm, 40).get(&MASTER_WORD) {
                let v = f32::from(raw >> 1) / 127.0;
                assert!((f32::from_bits(word) - v * v).abs() < 1e-6, "raw {raw}");
                sent.push(raw);
            }
        }
        // so the level trails `raw >> 1` by one step at most
        assert!(
            sent.windows(2).all(|w| w[0].abs_diff(w[1]) <= 3),
            "{sent:?}"
        );
        let (first, last) = (sent[0], *sent.last().unwrap());
        if up {
            assert!(first <= 8 && last >= 254, "{sent:?}");
        } else {
            assert!(first >= 250 && last <= 1, "{sent:?}");
        }
    }
}

/// Template and factory backup of the store, when both are there.
#[track_caller]
fn store() -> Option<(Vec<u8>, PathBuf)> {
    let Ok(template) = std::env::var("NS4_STORE_TEMPLATE") else {
        nord_testskip::skip("NS4_STORE_TEMPLATE unset");
        return None;
    };
    let template = std::fs::read(template).expect("template");
    let backup = std::env::var("NS4_FACTORY_BACKUP").map_or_else(
        |_| root(".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b"),
        PathBuf::from,
    );
    if !backup.exists() {
        nord_testskip::skip("factory bank not found (.reference/ or NS4_FACTORY_BACKUP)");
        return None;
    }
    Some((template, backup))
}

fn boot_program(code: &[u8], sram: &[u8], image: &[u8]) -> Arm0 {
    let mut arm = Arm0::boot(code, sram, Some(image)).expect("boot");
    run(&mut arm, 3000);
    arm
}

/// Words of `after` that are new or differ from `before`.
fn changed(before: &Words, after: &Words) -> Words {
    after
        .iter()
        .filter(|&(k, v)| before.get(k) != Some(v))
        .map(|(k, v)| (*k, *v))
        .collect()
}

#[test]
fn the_panel_wheel_sends_what_midi_cc1_sends() {
    let (Some((code, sram)), Some((template, backup))) = (images(), store()) else {
        return;
    };
    // factory programs with a wheel morph: E:45 `Vibra-Spin Whl`, C:42 `EP Chop Whl`
    for (bank, location) in [(4, 28), (2, 25)] {
        let image = program_store::from_backup(&template, &backup, bank, location).unwrap();
        let boot = || boot_program(&code, &sram, &image);
        // the programs send words with no input at all: that run is the control
        let (mut idle, mut panel, mut midi) = (boot(), boot(), boot());
        turn(&mut panel, panel_analog::WHEEL, 254);
        midi.midi(&[0xB0, 1, 127]);
        let idle = run(&mut idle, 600);
        let (from_panel, from_midi) = (run(&mut panel, 600), run(&mut midi, 600));
        let by_cc1 = changed(&idle, &from_midi);
        assert!(!by_cc1.is_empty(), "CC1 changes nothing over the idle run");
        assert_eq!(changed(&idle, &from_panel), by_cc1, "{bank}:{location}");
        assert_eq!(from_panel, from_midi, "{bank}:{location}");
    }
}

#[test]
fn every_seven_bit_step_of_the_wheel_is_applied() {
    let (Some((code, sram)), Some((template, backup))) = (images(), store()) else {
        return;
    };
    let image = program_store::from_backup(&template, &backup, 2, 25).unwrap();
    let mut idle = boot_program(&code, &sram, &image);
    let idle = run(&mut idle, 600);
    let mut arm = boot_program(&code, &sram, &image);
    turn(&mut arm, panel_analog::WHEEL, 0);
    let mut held = run(&mut arm, 600);
    // all 127 steps of the seven bit value, upwards from rest
    for v in 1..=127u8 {
        turn(&mut arm, panel_analog::WHEEL, v * 2);
        let now = run(&mut arm, 200);
        let moved = changed(&held, &now);
        assert!(moved.keys().any(|k| !idle.contains_key(k)), "v {v}");
        held.extend(now);
        // the low bit is dropped: the odd neighbour moves no wheel word
        turn(&mut arm, panel_analog::WHEEL, v * 2 + 1);
        let odd = changed(&held, &run(&mut arm, 200));
        assert!(
            odd.keys().all(|k| idle.contains_key(k)),
            "raw {}",
            v * 2 + 1
        );
    }
}
