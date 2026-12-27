//! The ARM's SMP post stage gate job: who opens `DM(0x9403E..)` and when it closes them again
//! (`docs/research/smp-gate-job.md`, OQ50, bean ns4-d83b). Needs the local images (`NS4_LLE_DIR`
//! with `arm/bank0_CODE.bin`, `bank0_SRAM.bin`, `eeprom.bin`); prints `SKIPPED` without them.
//! The piano file is synthetic (magic and version halfwords only, no vendor bytes).

use nord_arm::machine::Hook;
use nord_lle::arm::{Arm0, ArmHost};
use nord_lle::ffs_image::PIANO_VERSION;
use nord_lle::sound_bind::bind_library;

/// The generic path-1 DSP word writer `(comm, address, value)` (OS v1.66).
const DSP_WRITE: u32 = 0xC006_2E10;
const SMP_COMM: u32 = 4;
const GATES: [u32; 4] = [0x9403E, 0x94042, 0x94046, 0x9404A];
const ONE: u32 = 0x3F80_0000;
const BIND_TICK: u64 = 600;
const NOTE_TICK: u64 = 2_000;
const END_TICK: u64 = 2_600;
/// Player messages sent after the job has closed the gate, one every [`EVENT_STEP`] ticks from
/// [`NOTE_TICK`]: note on, sustain and sostenuto down, mod wheel, expression, channel pressure,
/// pitch bend, note off, a second note on.
const PLAYING: [[u8; 3]; 9] = [
    [0x90, 60, 100],
    [0xB0, 64, 127],
    [0xB0, 66, 127],
    [0xB0, 1, 100],
    [0xB0, 11, 100],
    [0xD0, 100, 0],
    [0xE0, 0, 0x60],
    [0x80, 60, 64],
    [0x90, 67, 100],
];
const EVENT_STEP: u64 = 60;

/// Backup-file bytes of a piano library file the select accepts: `CNSP` at `0x2C` and the version
/// halfword at the three offsets the validator reads (`ffs_image::piano_file` uses the same).
fn synthetic_piano() -> Vec<u8> {
    let mut f = vec![0u8; 0x2C + 0x700];
    f[0x2C..0x30].copy_from_slice(b"CNSP");
    for at in [4, 0x16, 0x61C] {
        f[0x2C + at..0x2C + at + 2].copy_from_slice(&PIANO_VERSION.to_be_bytes());
    }
    f
}

/// Gate writes not seen yet, as `(tick, address, value)`.
fn new_writes(arm: &Arm0, seen: &mut usize, tick: u64, out: &mut Vec<(u64, u32, u32)>) {
    let rows = arm.machine.call_captures.get(&DSP_WRITE);
    let rows = rows.map_or(&[][..], Vec::as_slice);
    out.extend(
        rows[*seen..]
            .iter()
            .filter(|r| r[0] == SMP_COMM && GATES.contains(&r[1]))
            .map(|r| (tick, r[1], r[2])),
    );
    *seen = rows.len();
}

/// Bytes of one [`PLAYING`] row: channel pressure has one data byte.
fn midi_bytes(m: &[u8; 3]) -> &[u8] {
    if m[0] & 0xF0 == 0xD0 {
        &m[..2]
    } else {
        m
    }
}

/// `(tick, address, value)` of every gate write of a run that binds at [`BIND_TICK`] and sends
/// [`PLAYING`] from [`NOTE_TICK`].
/// `(tick, address, value)` of one gate write.
type GateWrite = (u64, u32, u32);

/// The second value counts the SMP writes to other addresses from [`NOTE_TICK`] on, which shows
/// that the playing reached the SMP.
fn run() -> Option<(Vec<GateWrite>, usize)> {
    let dir = std::env::var("NS4_LLE_DIR").ok()?;
    let rd = |f: &str| std::fs::read(format!("{dir}/arm/{f}")).ok();
    let (code, sram) = (rd("bank0_CODE.bin")?, rd("bank0_SRAM.bin")?);
    let mut arm = Arm0::boot(&code, &sram, Some(&rd("eeprom.bin")?)).ok()?;
    arm.machine.add_hook(DSP_WRITE, Hook::CaptureCall);
    let (mut seen, mut out, mut msgs) = (0, Vec::new(), Vec::new());
    let mut before_playing = 0;
    for t in 0..END_TICK {
        if t == NOTE_TICK {
            before_playing = arm
                .machine
                .call_captures
                .get(&DSP_WRITE)
                .map_or(0, Vec::len);
        }
        if t == BIND_TICK {
            let r = bind_library(&mut arm.machine, &synthetic_piano(), 1, 1).expect("bind");
            assert_eq!(r.select_result, 0, "{r:x?}");
            new_writes(&arm, &mut seen, t, &mut out);
        }
        let step = t.checked_sub(NOTE_TICK).filter(|d| d % EVENT_STEP == 0);
        if let Some(m) = step.and_then(|d| PLAYING.get((d / EVENT_STEP) as usize)) {
            arm.midi(midi_bytes(m));
        }
        arm.tick().expect("tick");
        msgs.clear();
        arm.take_messages(&mut msgs);
        new_writes(&arm, &mut seen, t, &mut out);
    }
    let rows = arm.machine.call_captures.get(&DSP_WRITE);
    let all = rows.map_or(&[][..], Vec::as_slice);
    let played = all[before_playing..]
        .iter()
        .filter(|r| r[0] == SMP_COMM && !GATES.contains(&r[1]))
        .count();
    Some((out, played))
}

#[test]
fn the_synthetic_file_has_the_magic_and_the_three_version_halfwords() {
    let f = synthetic_piano();
    assert_eq!(&f[0x2C..0x30], b"CNSP");
    for at in [0x30, 0x42, 0x648] {
        assert_eq!(f[at..at + 2], PIANO_VERSION.to_be_bytes());
    }
}

#[test]
fn channel_pressure_is_sent_with_one_data_byte() {
    assert_eq!(midi_bytes(&PLAYING[5]), &[0xD0, 100]);
    assert_eq!(midi_bytes(&PLAYING[0]), &[0x90, 60, 100]);
    assert!(NOTE_TICK + EVENT_STEP * PLAYING.len() as u64 <= END_TICK);
}

#[test]
fn a_select_opens_the_gate_the_job_closes_it_and_playing_does_not_reopen_it() {
    let Some((w, played)) = run() else {
        nord_testskip::skip("NS4_LLE_DIR images not found");
        return;
    };
    println!("gate writes: {w:x?}; other SMP writes while playing: {played}");
    assert!(played > 0, "the playing did not reach the SMP");
    let boot: Vec<_> = w.iter().filter(|x| x.0 < BIND_TICK).collect();
    assert_eq!(boot.len(), 4, "{w:x?}");
    for (x, gate) in boot.iter().zip(GATES) {
        assert!(
            (400..460).contains(&x.0) && x.1 == gate && x.2 == 0,
            "{w:x?}"
        );
    }
    let after: Vec<_> = w.iter().filter(|x| x.0 >= BIND_TICK).collect();
    assert_eq!(
        after.len(),
        2,
        "one open, one close, none while playing: {w:x?}"
    );
    assert_eq!(*after[0], (BIND_TICK, GATES[0], ONE));
    let (tick, gate, value) = *after[1];
    assert_eq!((gate, value), (GATES[0], 0));
    assert!((1_000..1_200).contains(&(tick - BIND_TICK)), "{w:x?}");
}
