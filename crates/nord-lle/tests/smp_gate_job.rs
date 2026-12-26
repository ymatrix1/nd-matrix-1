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

/// `(tick, address, value)` of every gate write of a run that binds at [`BIND_TICK`] and plays one
/// MIDI note at [`NOTE_TICK`].
fn run() -> Option<Vec<(u64, u32, u32)>> {
    let dir = std::env::var("NS4_LLE_DIR").ok()?;
    let rd = |f: &str| std::fs::read(format!("{dir}/arm/{f}")).ok();
    let (code, sram) = (rd("bank0_CODE.bin")?, rd("bank0_SRAM.bin")?);
    let mut arm = Arm0::boot(&code, &sram, Some(&rd("eeprom.bin")?)).ok()?;
    arm.machine.add_hook(DSP_WRITE, Hook::CaptureCall);
    let (mut seen, mut out, mut msgs) = (0, Vec::new(), Vec::new());
    for t in 0..END_TICK {
        if t == BIND_TICK {
            let r = bind_library(&mut arm.machine, &synthetic_piano(), 1, 1).expect("bind");
            assert_eq!(r.select_result, 0, "{r:x?}");
            new_writes(&arm, &mut seen, t, &mut out);
        }
        if t == NOTE_TICK {
            arm.midi(&[0x90, 60, 100]);
        }
        arm.tick().expect("tick");
        msgs.clear();
        arm.take_messages(&mut msgs);
        new_writes(&arm, &mut seen, t, &mut out);
    }
    Some(out)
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
fn a_select_opens_the_gate_the_job_closes_it_and_a_note_does_not_reopen_it() {
    let Some(w) = run() else {
        println!("SKIPPED: NS4_LLE_DIR images not found");
        return;
    };
    println!("gate writes: {w:x?}");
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
        "one open, one close, none for the note: {w:x?}"
    );
    assert_eq!(*after[0], (BIND_TICK, GATES[0], ONE));
    let (tick, gate, value) = *after[1];
    assert_eq!((gate, value), (GATES[0], 0));
    assert!((1_000..1_200).contains(&(tick - BIND_TICK)), "{w:x?}");
}
