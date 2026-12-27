//! The piano library list from a synthetic file, and the firmware's own select
//! (`docs/research/ffs-mount.md` s4). Needs the local images (`NS4_LLE_DIR`, with
//! `arm/eeprom-piano.bin`); prints `SKIPPED` without them.
//!
//! In the `VERIFIED` comments below the claim is what the assertions read; code addresses and pcs
//! that no assertion reads are context from listings, not verified by the test.

mod ffs_addr;

use ffs_addr::at;
use nord_arm::machine::flash_dev::FlashDevice;
use nord_arm::machine::library::{device_image, TYPE_OFFSET};
use nord_arm::machine::{Hook, Machine};
use nord_core::lle_io::PanelEvent;
use nord_lle::arm::{Arm0, ArmHost};
use nord_lle::ffs_image::{lay_out, synthetic_file, SMP};

/// List add `(list, device, entry)` (callers: the directory walk `0xC00BA1F8`). VERIFIED: listing
/// `0xC00B90F8`, which increments `[list]` and copies the name; run by
/// `a_piano_is_listed_by_its_type_word_or_by_the_npno_extension`.
const LIST_ADD: u32 = 0xC00B_90F8;
/// SMP piano layer A gate word. VERIFIED: golden-audio s22;
/// `three_piano_select_detents_make_the_firmware_select_and_open_the_smp_gate`.
const GATE_A: u32 = 0x9403E;
const ONE: u32 = 0x3F80_0000;
const TURN_TICK: u32 = 300;

/// A synthetic piano file: name `name`, `CNSP` marker, synthetic body.
fn piano(name: &str) -> Vec<u8> {
    let mut npno = vec![0u8; 0x2C];
    npno.extend_from_slice(b"CNSP");
    npno.extend(synthetic_file(0x2000, 5));
    device_image(&npno, name)
}

/// Boots the real ARM with `image` as SMP file 1 (if any), optionally turns PIANO SELECT by
/// `detents` at tick 300 and runs `ticks`. Returns the machine and the SMP messages after the turn.
fn run(image: Option<&[u8]>, detents: i32, ticks: u32) -> Option<(Machine, Vec<(u32, u32)>)> {
    run_files(image.as_slice(), detents, ticks)
}

/// [`run`] with several SMP files, ids `1..=n` in order.
fn run_files(images: &[&[u8]], detents: i32, ticks: u32) -> Option<(Machine, Vec<(u32, u32)>)> {
    let dir = std::env::var("NS4_LLE_DIR").ok()?;
    let rd = |f: &str| std::fs::read(format!("{dir}/arm/{f}")).ok();
    let (code, sram, ee) = (
        rd("bank0_CODE.bin")?,
        rd("bank0_SRAM.bin")?,
        rd("eeprom-piano.bin")?,
    );
    let mut a = Arm0::boot_with(&code, &sram, Some(&ee), |m| {
        m.bus.capture_real_ports();
        m.install_dsp_return();
        let r = m.dsp_return.as_mut().unwrap();
        r.attach_flash(3, FlashDevice::sy());
        let mut smp = FlashDevice::smp();
        let mut first = 0;
        for (id, img) in (1..).zip(images) {
            first += lay_out(&mut smp, SMP, first, id, img);
        }
        r.attach_flash(4, smp);
        m.add_hook(m.layout.gpio_poll_pc, Hook::GpioReady);
        for pc in [
            at(m, LIST_ADD),
            m.layout.sound_select,
            m.layout.sound_loader,
        ] {
            m.add_hook(pc, Hook::CaptureCall);
        }
    })
    .expect("boot with the images present");
    let (mut got, mut out) = (Vec::new(), Vec::new());
    for t in 0..ticks {
        if t == TURN_TICK && detents != 0 {
            a.panel(PanelEvent::Encoder {
                index: 7,
                delta: detents as _,
            });
        }
        a.tick().expect("tick");
        out.clear();
        a.take_messages(&mut out);
        if t >= TURN_TICK {
            got.extend(
                out.iter()
                    .filter(|m| m.comm == 4)
                    .map(|m| (m.word1, m.word2)),
            );
        }
    }
    Some((a.machine, got))
}

fn calls(m: &Machine, pc: u32) -> usize {
    m.call_captures.get(&pc).map_or(0, Vec::len)
}

/// [`piano`] with the device header's type word cleared.
fn untyped(name: &str) -> Vec<u8> {
    let mut img = piano(name);
    img[TYPE_OFFSET..TYPE_OFFSET + 4].fill(0);
    img
}

#[test]
fn a_piano_is_listed_by_its_type_word_or_by_the_npno_extension() {
    // VERIFIED (this test, run, OS v1.66 and v1.68): the directory walk `0xC00BA1F8` reads the
    // header (name, type word at `0xA4`) and the list add `0xC00B90F8` runs when the type word is
    // the piano word or the name ends in `.npno`; with neither there is no call. The whole name
    // reaches the list entry at `[slot + 0x6428]`.
    let Some((mut m, _)) = run(Some(&untyped("Synth Piano.npno")), 0, 600) else {
        nord_testskip::skip("NS4_LLE_DIR or eeprom-piano.bin missing");
        return;
    };
    let list_add = at(&m, LIST_ADD);
    assert_eq!(
        m.read32(list_add) >> 16,
        0xE92D,
        "a function entry (`push`)"
    );
    assert_eq!(calls(&m, list_add), 1, "extension alone");
    let list = m.call_captures[&list_add][0][0];
    assert_eq!(m.read32(list), 1, "one list entry");
    let table = m.read32(list + 8);
    let array = m.read32(table);
    let slot = m.read32(array);
    let name: Vec<u8> = (0..16)
        .map(|i| m.bus.mem.read8(slot + 0x6428 + i))
        .collect();
    assert_eq!(&name, b"Synth Piano.npno", "the whole name is read");
    let (m, _) = run(Some(&piano("Synth Piano")), 0, 600).unwrap();
    assert_eq!(calls(&m, list_add), 1, "type word alone");
    let (m, _) = run(Some(&untyped("Synth Piano")), 0, 600).unwrap();
    assert_eq!(calls(&m, list_add), 0, "neither");
    let (m, _) = run(None, 0, 600).unwrap();
    assert_eq!(calls(&m, list_add), 0, "no file");
}

#[test]
fn three_piano_select_detents_make_the_firmware_select_and_open_the_smp_gate() {
    // VERIFIED (this test, run): with the list entry a PIANO SELECT turn of +3 detents reaches the
    // firmware's own select `0xC00AAA58` once and the SMP gets `DM(0x9403E) = 1.0` four ticks after
    // the turn is decoded (golden-audio s22 asked what re-opens the gate); without the file the
    // same turn calls no select and the gate is never opened. One detent does not select
    // (probe, not asserted). The load op `0xC00C0444` is not called, the synthetic body is not a
    // real piano, and no (page, position) pair reaches the SMP.
    let img = piano("Synth Piano.npno");
    let Some((m, with)) = run(Some(&img), 3, 1000) else {
        nord_testskip::skip("NS4_LLE_DIR or eeprom-piano.bin missing");
        return;
    };
    assert_eq!(calls(&m, m.layout.sound_select), 1);
    assert_eq!(calls(&m, m.layout.sound_loader), 0);
    assert!(with.contains(&(GATE_A, ONE)), "gate A opened");
    assert!(!with.iter().any(|&(w, _)| (0x9240A..0x92410).contains(&w)));
    let (m, without) = run(None, 3, 1000).unwrap();
    assert_eq!(calls(&m, m.layout.sound_select), 0);
    assert!(!without.contains(&(GATE_A, ONE)));
}

#[test]
fn a_real_npno_header_is_ok_and_the_select_runs_without_the_load_op() {
    // VERIFIED (this test, run, OS v1.66, local oracle only: `arm/piano.npno` is never committed
    // and the test returns early without it): the first 100,000 bytes of a real `.npno` are listed
    // as "Piano is ok" (slot state 0), the +3 turn selects it and opens gate A, the load op is not
    // called and no `0x9240A..` pair reaches the SMP. CORRECTION (ffs-mount s10): the earlier
    // "Piano is broken" here came from the 12 byte SMP stream head of `ffs_image`.
    let Ok(dir) = std::env::var("NS4_LLE_DIR") else {
        nord_testskip::skip("NS4_LLE_DIR unset");
        return;
    };
    let Ok(npno) = std::fs::read(format!("{dir}/arm/piano.npno")) else {
        nord_testskip::skip("arm/piano.npno missing");
        return;
    };
    let img = device_image(&npno[..100_000.min(npno.len())], "Real Piano.npno");
    let Some((m, got)) = run(Some(&img), 3, 1500) else {
        return;
    };
    assert_eq!(
        (
            calls(&m, at(&m, LIST_ADD)),
            calls(&m, m.layout.sound_select),
            calls(&m, m.layout.sound_loader),
        ),
        (1, 1, 0)
    );
    let mut m = m;
    let list = m.call_captures[&at(&m, LIST_ADD)][0][0];
    let table = m.read32(list + 8);
    let array = m.read32(table);
    let slot = m.read32(array);
    assert_eq!(m.read32(slot + 0x64C0), 0, "Piano is ok");
    assert_eq!(
        m.call_captures[&m.layout.sound_select][0][3],
        at(&m, 0xC011_FDFC),
        "called from the piano select view"
    );
    assert!(got.contains(&(GATE_A, ONE)));
    assert!(!got.iter().any(|&(w, _)| (0x9240A..0x92410).contains(&w)));
}

#[test]
fn naming_the_file_after_the_programs_piano_does_not_make_the_firmware_load_it() {
    // ASSUMED: the program in `eeprom-piano.bin` (stored record name "Astoria Grand") names its piano
    // that way. VERIFIED (this test, run; local oracle only): a library file with that name (and a suffix form of the real header) is
    // listed and selected after the +3 turn, but the load op `0xC00C0444` is still not called, so
    // (if the assumption holds) a name mismatch is not what withholds the load (docs/research/ffs-mount.md s6).
    for name in ["Astoria Grand.npno", "Astoria Grand Stw O Lrg.npno"] {
        let Some((m, _)) = run(Some(&piano(name)), 3, 1000) else {
            nord_testskip::skip("NS4_LLE_DIR or eeprom-piano.bin missing");
            return;
        };
        assert_eq!(
            (
                calls(&m, at(&m, LIST_ADD)),
                calls(&m, m.layout.sound_select),
                calls(&m, m.layout.sound_loader),
            ),
            (1, 1, 0),
            "{name}"
        );
    }
}

#[test]
fn the_selected_entry_is_the_list_index_and_the_load_op_stays_uncalled() {
    // VERIFIED (this test, run; local oracle only): with four library files (ids 1..4) the PIANO
    // SELECT turn passes the entry to the firmware's select as `r1`: +3 detents select entries 1
    // then 3 (one select per step of the turn). The load op `0xC00C0444` is not called for any
    // of them, so a one entry list was not what withheld the load (docs/research/ffs-mount.md s7).
    let files: Vec<Vec<u8>> = (1..=4).map(|i| piano(&format!("Piano {i}.npno"))).collect();
    let refs: Vec<&[u8]> = files.iter().map(Vec::as_slice).collect();
    let Some((m, _)) = run_files(&refs, 3, 1000) else {
        nord_testskip::skip("NS4_LLE_DIR or eeprom-piano.bin missing");
        return;
    };
    let entries: Vec<u32> = m.call_captures[&m.layout.sound_select]
        .iter()
        .map(|c| c[1])
        .collect();
    assert_eq!(entries, [1, 3]);
    assert_eq!(calls(&m, m.layout.sound_loader), 0);
}

/// Instruction word with its pc relative offsets cleared, so that moved code compares equal.
fn shape(w: u32) -> u32 {
    if w & 0x0E00_0000 == 0x0A00_0000 {
        w & 0xFF00_0000
    } else if w & 0x0F7F_0000 == 0x051F_0000 {
        w & 0xFF7F_F000
    } else {
        w
    }
}

#[test]
fn the_v1_68_address_table_matches_the_two_images() {
    let read = |v: &str| {
        let path = std::env::var_os(format!("NS4_ARM_CODE_{v}"))?;
        Some(std::fs::read(path).expect("image"))
    };
    let (Some(old), Some(new)) = (read("166"), read("168")) else {
        nord_testskip::skip("NS4_ARM_CODE_166 and _168 not set");
        return;
    };
    let word =
        |code: &[u8], at: usize| u32::from_le_bytes(code[at..at + 4].try_into().expect("word"));
    let holds = |code: &[u8], value: u32| (0..code.len() / 4).any(|i| word(code, 4 * i) == value);
    for (a, b) in ffs_addr::V168 {
        // the sample manager pointer is data, not code
        if a > 0xC055_0000 {
            assert!(holds(&old, a) && holds(&new, b), "{a:#x} {b:#x}");
            continue;
        }
        let window = |code: &[u8], at: u32| -> Vec<u32> {
            let at = (at - 0xC000_0000) as usize;
            (0..8).map(|i| shape(word(code, at + 4 * i))).collect()
        };
        assert_eq!(window(&old, a), window(&new, b), "{a:#x} {b:#x}");
    }
}
