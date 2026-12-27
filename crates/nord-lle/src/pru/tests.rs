use super::*;

/// ARM memory with only the header: SDRAM base and output buffer.
fn header(address: u32) -> Option<u32> {
    Some(match address.wrapping_sub(ARM_DATA) {
        0 => 0xC1C0_0000,
        4 => 0xD0,
        _ => 0,
    })
}

#[test]
fn nothing_runs_until_the_arm_has_written_the_header_and_a_program() {
    let mut d = PruDelay::new([0, 1]);
    assert!(!d.records(&mut |_| Some(0)));
    assert!(!d.records(&mut |_| None));
    assert!(d.records(&mut header));
    assert!(d
        .start(&mut header)
        .unwrap_err()
        .contains("no PRU0 program"));
    assert_eq!(d.iterate(0).unwrap(), None);
}

#[test]
fn line_words_go_to_the_slot_of_their_frame_and_end_the_settling() {
    let mut d = PruDelay::new([0, 1]);
    d.write = [0x40, 0x80];
    d.keep(1, 1, &[0; 8]);
    assert!(!d.heard);
    d.keep(1, 1, &[0x1122_3344; 8]);
    assert!(d.heard);
    assert_eq!(words(&d.mem.ring, 0x80 + 32), 0x1122_3344);
    assert_eq!(words(&d.mem.ring, 0x40), 0);
    d.mem.dram[8] = 1;
    d.settle().unwrap();
    assert!(
        d.settled.is_empty(),
        "no settling once a line word was sent"
    );
}

/// The firmware's own program (`NS4_PRU0=target/pru0.bin`, from `tools/pru_delay.py extract`;
/// never committed): a synth unit's and a piano unit's taps land at their words of the frame,
/// `lenA` behind the write position.
#[test]
fn the_firmware_program_reads_the_taps_at_their_times() {
    let Some(path) = std::env::var_os("NS4_PRU0") else {
        nord_testskip::skip("set NS4_PRU0");
        return;
    };
    let program = std::fs::read(path).unwrap();
    assert_eq!(program.len(), 4 * super::CODE_WORDS as usize);
    // the program's last `JMP` (opcode byte `0x21`, target in bits 23..8) closes its frame loop
    let last_jump = (0..super::CODE_WORDS as usize)
        .rev()
        .map(|i| words(&program, 4 * i))
        .find(|w| w >> 24 == 0x21)
        .expect("a jump");
    assert_eq!((last_jump >> 8) & 0xFFFF, super::LOOP);
    let mut arm = |address: u32| -> Option<u32> {
        if let Some(at) = address.checked_sub(ARM_CODE) {
            return Some(
                program
                    .get(at as usize..at as usize + 4)
                    .map_or(0, |w| words(w, 0)),
            );
        }
        let at = address - ARM_DATA;
        if at < 8 {
            return Some([0xC1C0_0000, 0xD0][at as usize / 4]);
        }
        let (unit, field) = ((at - 8) / 12, (at - 8) % 12 / 4);
        // unit 0 (synth): 200 samples at 2F; unit 3 (piano): 300 samples at F
        let time = match unit {
            0 => 200,
            3 => 300,
            _ => 0,
        };
        Some(match (unit, field) {
            (10.., _) => 0,
            (_, 2) => super::UNIT_FLAGS[unit as usize] << 16,
            _ => time,
        })
    };
    let mut d = PruDelay::new([0, 1]);
    assert!(d.records(&mut arm));
    d.start(&mut arm).unwrap();
    // the initialisation cleared the records: the ARM's words are copied again
    assert!(d.records(&mut arm));
    // every ring slot holds its own number in the two tapped columns
    for slot in 0..RING_BYTES / 64 {
        for column in [0, 24] {
            d.mem.ring[64 * slot + column..64 * slot + column + 4]
                .copy_from_slice(&(slot as u32).to_le_bytes());
        }
    }
    for _ in 0..4 {
        d.iterate(0).unwrap();
    }
    let frame = d.iterate(0).unwrap().unwrap();
    let slot = d.write[0] / 64;
    let slots = (RING_BYTES / 64) as u32;
    assert_eq!(
        frame[0],
        (slot + slots - 100) % slots,
        "synth: 200 samples are 100 slots"
    );
    assert_eq!(
        frame[12],
        (slot + slots - 300) % slots,
        "piano: a slot a sample"
    );
}
