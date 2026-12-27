//! A piano file the firmware's own validator accepts: the select proceeds, a note reaches the SMP
//! (`docs/research/ffs-mount.md` s8, bean ns4-veju, OQ49). Needs the local images (`NS4_LLE_DIR`
//! with `arm/bank0_CODE.bin`, `bank0_SRAM.bin`, `eeprom-piano.bin`); prints `SKIPPED` without them.
//!
//! In the `VERIFIED` comments below the claim is what the assertions read; code addresses and pcs
//! that no assertion reads are context from listings, not verified by the test.

mod ffs_addr;

use ffs_addr::at;
use nord_arm::machine::flash_dev::FlashDevice;
use nord_arm::machine::library::device_image;
use nord_arm::machine::{Hook, Machine};
use nord_core::lle_io::PanelEvent;
use nord_lle::arm::{Arm0, ArmHost};
use nord_lle::ffs_image::{lay_out, piano_file, synthetic_file, SMP};
use nord_lle::smp_refill::{parse_strokes, stroke_page};

const LIST_ADD: u32 = 0xC00B_90F8;
const SELECT: u32 = 0xC00A_AA58;
/// The select's tail call for a slot in state 0 (listing `0xC00AAC38`).
const ACTIVATE: u32 = 0xC00A_3988;
const LOADER: u32 = 0xC00C_0444;
/// Event router call sites: `blx` of the observer's slot `+0x1C` (listing `0xC00CCFB8 / 0xC00CCFD8`).
const OBSERVE: [u32; 2] = [0xC00C_CFB8, 0xC00C_CFD8];
const TURN_TICK: u32 = 300;
const NOTE_TICK: u32 = 700;
/// Sound slot state word `[slot + 0x64C0]`: 0 "Piano is ok", 1 / 4 "Unsupported version", 2 / 3
/// "Piano is broken" (name table `0xC02AE0EC`, read by `0xC00B2920`).
const STATE_OK: u32 = 0;
const STATE_UNSUPPORTED: u32 = 4;

struct Run {
    m: Machine,
    /// `(tick, word1, word2)` of every SMP message from the turn on.
    smp: Vec<(u32, u32, u32)>,
}

fn run(img: &[u8], note: bool, ticks: u32) -> Option<Run> {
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
        lay_out(&mut smp, SMP, 0, 1, img);
        r.attach_flash(4, smp);
        m.add_hook(m.layout.gpio_poll_pc, Hook::GpioReady);
        // a voice that finds sample data waits on the DSP's voice status
        m.add_hook(m.layout.status_poll_pc, Hook::StatusReady);
        for pc in [LIST_ADD, SELECT, ACTIVATE, LOADER] {
            m.add_hook(at(m, pc), Hook::CaptureCall);
        }
        for pc in OBSERVE {
            m.add_hook(at(m, pc), Hook::CaptureEvent);
        }
    })
    .expect("boot with the images present");
    let (mut out, mut smp) = (Vec::new(), Vec::new());
    for t in 0..ticks {
        if t == TURN_TICK {
            a.panel(PanelEvent::Encoder {
                index: 7,
                delta: 3 as _,
            });
        }
        if note && t == NOTE_TICK {
            a.midi(&[0x90, 60, 100]);
        }
        a.tick().expect("tick");
        out.clear();
        a.take_messages(&mut out);
        if t >= TURN_TICK {
            smp.extend(
                out.iter()
                    .filter(|m| m.comm == 4)
                    .map(|m| (t, m.word1, m.word2)),
            );
        }
    }
    Some(Run { m: a.machine, smp })
}

fn calls(m: &Machine, pc: u32) -> usize {
    m.call_captures.get(&at(m, pc)).map_or(0, Vec::len)
}

/// State word of list entry 0: list from the list add's argument, `[list + 8]` -> array.
fn slot_state(m: &mut Machine) -> u32 {
    let list = m.call_captures[&at(m, LIST_ADD)][0][0];
    let table = m.read32(list + 8);
    let array = m.read32(table);
    let slot = m.read32(array);
    m.read32(slot + 0x64C0)
}

macro_rules! run_or_skip {
    ($img:expr, $note:expr, $ticks:expr) => {
        match run($img, $note, $ticks) {
            Some(r) => r,
            None => {
                nord_testskip::skip("NS4_LLE_DIR or eeprom-piano.bin missing");
                return;
            }
        }
    };
}

#[test]
fn a_piano_with_the_version_halfwords_is_ok_and_the_select_reaches_the_activation() {
    // VERIFIED (this test, run, local oracle): the validator `0xC00B92E4` marks the slot of
    // `piano_file` "Piano is ok" (state 0); the PIANO SELECT +3 turn then runs the select, which
    // tail-calls `0xC00A3988` (listing `0xC00AAC38`) once. The load op is not needed for this.
    let mut r = run_or_skip!(&piano_file("Synth Piano.npno", 0x2000), false, 1000);
    assert_eq!(slot_state(&mut r.m), STATE_OK);
    assert_eq!(calls(&r.m, SELECT), 1);
    assert_eq!(calls(&r.m, ACTIVATE), 1);
    assert_eq!(calls(&r.m, LOADER), 0);
}

#[test]
fn a_random_body_is_refused_and_the_select_returns_before_the_activation() {
    // VERIFIED (this test, run, OS v1.66 and v1.68): `CNSP` and random bytes (no version
    // halfwords) is state 4 "Unsupported version", so the select (`0xC00AAA58`, listing
    // `0xC00AAAF8`) returns at once without the activation.
    let mut npno = vec![0u8; 0x2C];
    npno.extend_from_slice(b"CNSP");
    npno.extend(synthetic_file(0x2000, 5));
    let mut r = run_or_skip!(&device_image(&npno, "Synth Piano.npno"), false, 1000);
    assert_eq!(slot_state(&mut r.m), STATE_UNSUPPORTED);
    assert_eq!(calls(&r.m, SELECT), 1);
    assert_eq!(calls(&r.m, ACTIVATE), 0);
}

#[test]
fn a_note_after_the_select_reaches_the_smp_only_with_a_valid_piano() {
    // VERIFIED (this test, run): MIDI note on 60 at tick 700 after the +3 select. With the valid
    // file the SMP gets the voice start words (first at tick 701, e.g. `DM(0x92856) = 1.0` and the
    // velocity gain `DM(0x92858)`; 29 words after the note tick in this run); with the refused one nothing follows the settle write. No
    // `DM(0x9240A..)` pair arrives in 1,500 ticks in either run (the sample tables are empty).
    let ok = run_or_skip!(&piano_file("Synth Piano.npno", 0x2000), true, 1500);
    let after: Vec<_> = ok.smp.iter().filter(|m| m.0 > NOTE_TICK).collect();
    assert!(after.len() >= 20, "{} words", after.len());
    assert!(after.iter().any(|m| (m.1, m.2) == (0x92856, 0x3F80_0000)));
    assert!(!ok.smp.iter().any(|m| (0x9240A..0x92410).contains(&m.1)));
    let mut npno = vec![0u8; 0x2C];
    npno.extend_from_slice(b"CNSP");
    npno.extend(synthetic_file(0x2000, 5));
    let bad = run_or_skip!(&device_image(&npno, "Synth Piano.npno"), true, 1500);
    assert!(bad.smp.iter().filter(|m| m.0 > NOTE_TICK).count() < 5);
}

#[test]
fn the_event_router_delivers_only_types_2_to_5_and_never_the_counted_type_0xb() {
    // VERIFIED (this test, run): types `[ev + 4]` seen by the observer calls at `0xC00CCFD8` over
    // the boot, the select turn and a note: exactly {2, 3, 4, 5}; the site `0xC00CCFB8` is never
    // reached. The observers `0xC00BB764` count type 5 and type 0xB only, and 0xB never arrives,
    // so no event the harness lacks sits between the select and the activation.
    let r = run_or_skip!(&piano_file("Synth Piano.npno", 0x2000), true, 1500);
    let types: std::collections::BTreeSet<u32> = r.m.call_captures[&at(&r.m, OBSERVE[1])]
        .iter()
        .map(|c| c[2])
        .collect();
    assert_eq!(types, [2, 3, 4, 5].into());
    assert_eq!(calls(&r.m, OBSERVE[0]), 0);
}

#[test]
fn a_whole_real_piano_mounts_and_a_note_starts_one_voice_without_the_load_op() {
    // VERIFIED (this test, run, OS v1.66 and v1.68, local oracle only: `arm/piano.npno` is never
    // committed and the test returns early without it): the whole file (148 MB, over 1,000 SMP
    // blocks) is "Piano is ok", and a note after the firmware's own select writes a voice step
    // word `DM(0x92529)`. The load op is not called and no `0x9240A..` pair arrives. This voice is
    // NOT shown to be the one the harness bind starts (ffs-mount s10).
    let Ok(dir) = std::env::var("NS4_LLE_DIR") else {
        nord_testskip::skip("NS4_LLE_DIR unset");
        return;
    };
    let Ok(npno) = std::fs::read(format!("{dir}/arm/piano.npno")) else {
        nord_testskip::skip("arm/piano.npno missing");
        return;
    };
    let mut r = run_or_skip!(&device_image(&npno, "Real Piano.npno"), true, 1000);
    assert_eq!(slot_state(&mut r.m), STATE_OK);
    assert!(r
        .smp
        .iter()
        .any(|m| m.0 > NOTE_TICK && m.1 == 0x92529 && m.2 != 0));
    assert!(!r.smp.iter().any(|m| (0x9240A..0x92410).contains(&m.1)));
    assert_eq!(calls(&r.m, LOADER), 0);
    // VERIFIED (this run): the voice's stroke descriptor `rec[-11..-9]` (directory index, page,
    // frames) names stroke 2, not the note's (the harness bind writes stroke 513 for note 60,
    // `ffs-mount.md` s10.6), and counts its page in mono units, twice the stereo page law.
    let strokes = parse_strokes(&npno).expect("stroke table");
    let word = |w: u32| {
        r.smp
            .iter()
            .rfind(|m| m.0 > NOTE_TICK && m.1 == w)
            .unwrap()
            .2
    };
    let s2 = &strokes[2];
    assert_eq!(s2.channels, 2);
    assert_eq!(word(0x9283D), 0, "directory index");
    assert_eq!(Some(word(0x9283E)), stroke_page(s2).map(|p| 2 * p), "page");
    assert_eq!(word(0x9283F), s2.frames, "frames");
}
