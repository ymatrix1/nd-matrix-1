//! Panel, pedal and keybed values of `nord-lle` compared with what the firmware itself does: key,
//! encoder and pot event ids, the MIDI controller dispatch and the UART2 set-up.
//!
//! Needs local, never committed images (D20, D128): `NS4_LLE_DIR` with
//! `arm/{bank0_CODE.bin,bank0_SRAM.bin,eeprom-blank.bin}` of OS v1.66. Build the blank EEPROM
//! with `python tools/make_program_eeprom.py - - <path>`; no other image gives these values.
//! Without the variable every test prints `SKIPPED`; with it, a missing file fails.

mod fw_values_common;

use fw_values_common::boot;
use nord_core::lle_io::PanelEvent;
use nord_lle::arm::{Arm0, ArmHost};
use nord_lle::{keybed, panel_analog};
use std::collections::BTreeSet;

/// The call of every event subscriber in the UI task (`tools/arm_events.py::DISPATCH_CALL`).
const DISPATCH_CALL: u32 = 0xC00A_035C;
const TAG_POT: u32 = 0xC053_F9C8;
const TAG_ENCODER: u32 = 0xC053_F9CC;
const TAG_KEY: u32 = 0xC053_F9D0;

/// Runs `ticks` ticks and returns `(tag, id)` of every event a subscriber got.
fn events(a: &mut Arm0, ticks: u32) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let mut sink = Vec::new();
    for _ in 0..ticks {
        a.tick().expect("tick");
        a.take_messages(&mut sink);
        let m = &mut a.machine;
        let rows = m.call_captures.remove(&DISPATCH_CALL).unwrap_or_default();
        for row in rows {
            let entry = m.read32(row[0] + 4);
            out.push((m.read32(entry), m.read32(entry + 8)));
        }
    }
    out
}

/// The ids of the events with `tag`.
fn ids(events: &[(u32, u32)], tag: u32) -> BTreeSet<u32> {
    events.iter().filter(|e| e.0 == tag).map(|e| e.1).collect()
}

fn hooked() -> Option<Arm0> {
    let mut a = boot()?;
    events(&mut a, 600);
    a.machine.add_hook(
        DISPATCH_CALL,
        nord_arm::machine::Hook::CaptureRegs([13, 0, 1, 2]),
    );
    Some(a)
}

#[test]
fn each_mapped_key_posts_its_firmware_id() {
    let Some(mut a) = hooked() else { return };
    for id in [16u8, 17, 36, 118, 145, 146, 147] {
        assert!(a.panel(PanelEvent::Key { id, pressed: true }), "{id}");
        let mut got = events(&mut a, 400);
        a.panel(PanelEvent::Key { id, pressed: false });
        got.extend(events(&mut a, 600));
        assert_eq!(ids(&got, TAG_KEY), [u32::from(id)].into(), "key {id}");
    }
}

#[test]
fn each_mapped_encoder_posts_its_firmware_id() {
    let Some(mut a) = hooked() else { return };
    for index in [7u8, 6, 15, 14, 13] {
        assert!(a.panel(PanelEvent::Encoder { index, delta: 2 }), "{index}");
        let got = events(&mut a, 600);
        assert_eq!(
            ids(&got, TAG_ENCODER),
            [u32::from(index)].into(),
            "encoder {index}"
        );
    }
}

/// Pots that post nothing under the default program because their section or effect is off.
const SECTION_OFF: [u16; 9] = [1, 4, 31, 32, 34, 36, 37, 39, 42];

#[test]
fn every_panel_pot_posts_the_event_of_its_index() {
    let Some(mut a) = hooked() else { return };
    let base = panel_analog::BASE;
    for n in 0..43u16 {
        let id = base + n;
        let mut got = Vec::new();
        for value in [40u16 << 8, 210 << 8, 120 << 8] {
            assert!(a.panel(PanelEvent::Analog { id, value }), "pot {n}");
            got.extend(events(&mut a, 120));
        }
        let want: BTreeSet<u32> = if SECTION_OFF.contains(&n) {
            BTreeSet::new()
        } else {
            [u32::from(n)].into()
        };
        assert_eq!(ids(&got, TAG_POT), want, "pot {n}");
    }
    let end = PanelEvent::Analog {
        id: base + 43,
        value: 0,
    };
    assert!(!a.panel(end), "there is no 44th pot");
}

#[test]
fn the_uart_set_up_and_its_receive_interrupt_match_the_keybed_model() {
    const UART2: u32 = 0x01D0_D000;
    let Some(mut a) = boot() else { return };
    let m = &mut a.machine;
    let byte = |m: &mut nord_arm::machine::Machine, at: u32| u64::from(m.bus.mem.read8(UART2 + at));
    let divisor = byte(m, 0x20) | byte(m, 0x24) << 8;
    assert_eq!(divisor, keybed::UART_DIVISOR);
    let lcr = byte(m, 0x0C);
    // start, data, parity and stop bits of one character
    let bits = 1 + (lcr & 3) + 5 + (lcr >> 3 & 1) + 1 + (lcr >> 2 & 1);
    assert_eq!(bits, keybed::BITS_PER_BYTE);
    // the interrupt handler drains the queue through the status and data registers
    let before = a.machine.bus.uart2.as_ref().expect("board").reads;
    a.midi(&[0x90, 60, 100]);
    for _ in 0..50 {
        a.tick().expect("tick");
    }
    let uart = a.machine.bus.uart2.as_ref().expect("board");
    assert!(uart.queue.is_empty(), "{} bytes left", uart.queue.len());
    eprintln!("reads {before} -> {}", uart.reads);
    assert_eq!(uart.reads - before, 3);
}

/// The immediates of the `cmp rN, #imm` words in the firmware's MIDI controller dispatch.
#[test]
fn the_controller_dispatch_compares_the_pedal_numbers_the_input_sends() {
    use nord_core::lle_io::Pedal;
    const DISPATCH: u32 = 0xC008_5780;
    let Some(mut a) = boot() else { return };
    let compared: BTreeSet<u32> = (DISPATCH..DISPATCH + 0x100)
        .step_by(4)
        .map(|at| a.machine.read32(at))
        .filter(|w| w & 0xFFF0_FF00 == 0xE350_0000)
        .map(|w| w & 0xFF)
        .collect();
    eprintln!("compared {compared:?}");
    for pedal in [Pedal::Sustain, Pedal::Sostenuto, Pedal::Soft] {
        let cc = u32::from(nord_lle::input::pedal_cc(pedal));
        assert!(compared.contains(&cc), "{pedal:?} {cc} not in {compared:?}");
    }
    // the control pedal number is not in that dispatch, yet the firmware acts on it
    let control = nord_lle::input::pedal_cc(Pedal::Control);
    let mut sent = |value: u8| {
        let mut out = Vec::new();
        for _ in 0..600 {
            a.tick().expect("tick");
            a.take_messages(&mut out);
        }
        out.clear();
        a.midi(&[0xB0, control, value]);
        for _ in 0..200 {
            a.tick().expect("tick");
            a.take_messages(&mut out);
        }
        out.len()
    };
    let (down, up) = (sent(127), sent(0));
    eprintln!("CC {control}: {down} and {up} messages");
    assert!(down > 0 && up > 0);
}
