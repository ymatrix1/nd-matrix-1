//! The keybed model alone (a made-up PRU program), and the real firmware with it. The second kind
//! runs for every OS version whose `NS4_ARM_CODE_166` / `_168` and `NS4_ARM_SRAM_166` / `_168`
//! are set and skips otherwise: `cargo test --release -p nord-arm --lib keybed`.

use super::*;
use crate::machine::idle::IdleStats;
use crate::machine::Stop;
use std::collections::BTreeSet;

/// ARM SRAM address PRU1 copies each finished scan to (the firmware passes it to the program).
const MATRIX: u32 = 0x8000_F840;
/// UART2 transmit holding register: the firmware's MIDI out.
const UART2_THR: u32 = 0x01D0_D000;

#[test]
fn contacts_land_on_their_line_and_group() {
    let mut k = Keybed::default();
    k.set_contacts(0, 7);
    k.set_contacts(8 * 5 + 3, 1);
    k.set_contacts(8 * 10 + 7, 7);
    k.set_contacts(200, 7);
    k.select = 1;
    assert_eq!((k.row(0), k.row(4)), (7, 0));
    k.select = 1 << 3;
    assert_eq!(k.row(2), 1);
    k.select = 1 << 7;
    assert_eq!(k.row(4), 7);
    k.set_contacts(8 * 10 + 7, 0);
    assert_eq!(k.row(4), 0);
    assert_eq!(
        (
            key_of_note(27),
            key_of_note(28),
            key_of_note(100),
            key_of_note(101)
        ),
        (None, Some(7), Some(79), None)
    );
}

/// Made-up program: wait for an event, select line 0, copy the first row byte to data RAM
/// `0x20`, count the event at `0x24`, wait again.
#[test]
fn the_program_reads_the_port_on_each_event_once_started() {
    const fn w(r: u32) -> u32 {
        0xE0 | r
    }
    let ldi = |rd: u32, imm: u32| (1 << 29) | (2 << 25) | (1 << 24) | (imm << 8) | w(rd);
    // `.w2`, the upper half of a register
    let ldi_hi = |rd: u32, imm: u32| (1 << 29) | (2 << 25) | (1 << 24) | (imm << 8) | 0xC0 | rd;
    let wait = (6 << 29) | (1 << 27) | (1 << 24) | (31 << 16) | (w(31) << 8);
    // one byte through a register base: `sbbo`/`lbbo` rd.b0, base, 0, 1
    let one =
        |load: u32, rd: u32, base: u32| (7 << 29) | (load << 28) | (1 << 24) | (base << 8) | rd;
    let add = |rd: u32| (1 << 24) | (1 << 16) | (w(rd) << 8) | w(rd);
    let jmp = |to: u32| (1 << 29) | (1 << 24) | (to << 8);
    let program = [
        ldi(1, 0x4000),
        ldi_hi(1, 0x6200),
        ldi(3, 1),
        ldi(5, 0x20),
        ldi(6, 0x24),
        wait,
        one(0, 3, 1),
        one(1, 4, 1),
        one(0, 4, 5),
        add(7),
        one(0, 7, 6),
        jmp(5),
    ];
    let mut m = Machine::new();
    m.attach_keybed();
    for (i, word) in program.iter().enumerate() {
        m.write32(PRU1_CODE + 4 * i as u32, *word);
    }
    m.keybed.as_mut().expect("keybed").set_contacts(0, 5);
    // not enabled, then enabled with no countdown: nothing runs
    m.keybed_elapse(1);
    m.write32(PRU1_CONTROL, CONTROL_ENABLE);
    m.keybed_elapse(1);
    assert_eq!(m.keybed.as_ref().expect("keybed").events, 0);
    m.write32(PRU1_DATA + COUNTDOWN, 1);
    m.keybed_elapse(3);
    let k = m.keybed.as_ref().expect("keybed");
    assert_eq!((k.events, k.error.clone()), (3, None));
    assert_eq!(m.bus.mem.read8(PRU1_DATA + 0x20), 5);
    assert_eq!(m.bus.mem.read8(PRU1_DATA + 0x24), 3);
}

fn image(name: &str) -> Option<Vec<u8>> {
    let path = std::env::var_os(name)?;
    Some(std::fs::read(&path).unwrap_or_else(|e| panic!("{name}={path:?}: {e}")))
}

/// A booted machine with the keybed attached and settled, per available OS version.
#[track_caller]
fn booted() -> Vec<(&'static str, Machine)> {
    ["166", "168"]
        .into_iter()
        .filter_map(|v| {
            let code = image(&format!("NS4_ARM_CODE_{v}"));
            let sram = image(&format!("NS4_ARM_SRAM_{v}"));
            let (Some(code), Some(sram)) = (code, sram) else {
                nord_testskip::skip(format_args!("NS4_ARM_CODE_{v} / NS4_ARM_SRAM_{v} unset"));
                return None;
            };
            let mut m = Machine::new();
            m.prepare_system(&code, &sram).expect("init array");
            m.attach_keybed();
            let (_, _, stop) = m.boot_system(1_500_000_000, &mut IdleStats::default());
            assert_eq!(stop, Stop::StopPc, "v{v}");
            m.install_dsp_ports();
            m.enable_real_timer();
            run(&mut m, 2_000);
            Some((v, m))
        })
        .collect()
}

/// Runs `ticks` timer periods and returns the MIDI out bytes written in them.
fn run(m: &mut Machine, ticks: u32) -> Vec<u8> {
    let mut idle = IdleStats::default();
    let mut out = Vec::new();
    for _ in 0..ticks {
        m.bus.watch_registers(&[(UART2_THR, UART2_THR + 1)]);
        assert_eq!(m.run_tick_idle(200_000, &mut idle), Stop::Budget);
        let trace = m.bus.trace.take().expect("trace");
        out.extend(trace.stores.keys().map(|k| k.2 as u8));
        m.drain_messages();
    }
    out
}

/// Closes the contacts of `key` in order, `transit` ticks apart, and holds them.
fn press(m: &mut Machine, key: u8, transit: u32) -> Vec<u8> {
    let mut out = Vec::new();
    for (contacts, ticks) in [(1, transit), (3, transit), (7, 200)] {
        m.keybed
            .as_mut()
            .expect("keybed")
            .set_contacts(key, contacts);
        out.extend(run(m, ticks));
    }
    out
}

fn release(m: &mut Machine, key: u8, transit: u32) -> Vec<u8> {
    let mut out = Vec::new();
    for (contacts, ticks) in [(3, transit), (1, transit), (0, 200)] {
        m.keybed
            .as_mut()
            .expect("keybed")
            .set_contacts(key, contacts);
        out.extend(run(m, ticks));
    }
    out
}

#[test]
fn the_firmware_starts_pru1_as_the_model_reads_it() {
    for (v, mut m) in booted() {
        let k = m.keybed.as_ref().expect("keybed");
        assert_eq!(k.error, None, "v{v}");
        assert!(k.events > 0, "v{v}: PRU1 never started");
        assert_eq!(m.read32(PRU1_CONTROL) & CONTROL_ENABLE, CONTROL_ENABLE);
        assert_eq!(m.bus.mem.read8(PRU1_DATA + COUNTDOWN), 0, "v{v}");
        // the program copied the ARM's key mask: one bit per contact of 73 keys
        let mask: u32 = (0..11)
            .map(|i| m.read32(PRU1_DATA + 0x40 + 4 * i).count_ones())
            .sum();
        assert_eq!(mask, 3 * 73, "v{v}");
    }
}

#[test]
fn a_key_reaches_the_arm_buffer_at_its_word_and_group() {
    for (v, mut m) in booted() {
        // position 8 * 5 + 3: group 5 of line 3, which the program reads into word 7 - 3
        m.keybed.as_mut().expect("keybed").set_contacts(43, 7);
        run(&mut m, 50);
        let words: Vec<u32> = (0..11).map(|i| m.read32(MATRIX + 4 * i)).collect();
        let mut want = [0u32; 11];
        want[4] = 7 << 16;
        assert_eq!(words, want, "v{v}");
    }
}

#[test]
fn a_pressed_key_is_sent_as_its_note_and_released() {
    for (v, mut m) in booted() {
        for note in [28, 61, 100] {
            let key = key_of_note(note).expect("note on the board");
            let on: BTreeSet<u8> = press(&mut m, key, 96).into_iter().collect();
            assert!(
                on.contains(&0x90) && on.contains(&note),
                "v{v} {note}: {on:x?}"
            );
            let off: BTreeSet<u8> = release(&mut m, key, 96).into_iter().collect();
            assert!(
                off.contains(&0x80) && off.contains(&note),
                "v{v} {note}: {off:x?}"
            );
        }
    }
}

#[test]
fn a_faster_press_sends_a_higher_velocity() {
    for (v, mut m) in booted() {
        let key = key_of_note(61).expect("note on the board");
        let velocities: Vec<u8> = [48, 96, 192]
            .into_iter()
            .map(|transit| {
                let on = press(&mut m, key, transit);
                release(&mut m, key, 96);
                let at = on.iter().position(|b| *b == 61).expect("note on");
                on[at + 1]
            })
            .collect();
        assert!(
            velocities.windows(2).all(|w| w[0] > w[1]),
            "v{v}: {velocities:?}"
        );
    }
}

#[test]
fn a_stroke_closes_and_opens_one_contact_at_a_time() {
    let mut k = Keybed {
        select: 1,
        ..Keybed::default()
    };
    let mut seen = Vec::new();
    let mut run = |k: &mut Keybed, ticks| {
        for _ in 0..ticks {
            k.move_keys();
            if seen.last() != Some(&k.row(0)) {
                seen.push(k.row(0));
            }
        }
    };
    k.press(0, 127);
    k.press(200, 127);
    run(&mut k, 100);
    k.release(0);
    run(&mut k, 400);
    assert_eq!(seen, [1, 3, 7, 3, 1, 0]);
}

#[test]
fn the_strike_of_a_velocity_is_sent_as_that_velocity() {
    for (v, mut m) in booted() {
        let key = key_of_note(61).expect("note on the board");
        for velocity in [20, 50, 80, 100, 127] {
            m.keybed.as_mut().expect("keybed").press(key, velocity);
            let on = run(&mut m, 1_600);
            m.keybed.as_mut().expect("keybed").release(key);
            run(&mut m, 600);
            let at = on.iter().position(|b| *b == 61).expect("note on");
            let sent = on[at + 1];
            assert!(sent.abs_diff(velocity) <= 2, "v{v}: {velocity} sent {sent}");
        }
    }
}

#[test]
fn only_notes_of_the_first_channel_become_strokes() {
    let mut m = Machine::new();
    assert!(!m.keybed_midi(&[0x90, 61, 100]), "no keybed");
    m.attach_keybed();
    assert!(m.keybed_midi(&[0x90, 61, 100]));
    assert!(m.keybed_midi(&[0x90, 61, 0]));
    assert!(m.keybed_midi(&[0x80, 61, 64]));
    for other in [
        &[0x91, 61, 100][..],
        &[0xB0, 64, 127],
        &[0x90, 20, 100],
        &[0x90],
    ] {
        assert!(!m.keybed_midi(other), "{other:x?}");
    }
}
