#!/usr/bin/env python3
"""Which piano keys the ARM damps at a note-off: the keys without a damper ring on.

Strikes and releases single keys in the ARM emulator and compares the sample DSP voice records the
note-off writes to with those the note-on filled. From the sound's byte `0x439` up none of the
note's records is written
(`crates/nord-core/src/piano/top_keys.rs`).

    python tools/arm_piano_top_keys.py <CODE> <SRAM> --cache target/keydown.snap \
        --ns4b "<backup>.ns4b" --npno "Piano/Grand/Royal Grand 3D XL 6.1.npno"

Reads the local firmware only; prints derived numbers (never commit the firmware or the sounds).
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

DSP_WRITE = 0xC0062E10
SMP_CHIP = 4
FIRST_UNDAMPED = 0x439
# Voice records: `0x36` words each. Any base below the pool gives stable record numbers.
RECORD_BASE, RECORD_LEN = 0x92000, 0x36
POOL = range(0x92700, 0x94100)


def record(address: int) -> int:
    """Record number of a DM address of the voice pool."""
    return (address - RECORD_BASE) // RECORD_LEN


def note_records(note_on: list[tuple[int, int, int]]) -> set[int]:
    """The records a note-on filled, from its `(address, value, caller)` writes."""
    return {record(a) for a, _, _ in note_on if a in POOL}


def written_records(note_off: list[tuple[int, int, int]]) -> set[int]:
    """The voice records a note-off wrote to, whichever release routine ran."""
    return {record(a) for a, _, _ in note_off if a in POOL}


def damps(note_on: list[tuple[int, int, int]], note_off: list[tuple[int, int, int]]) -> bool:
    """`True` when the note-off wrote to one of the note's own records."""
    return bool(note_records(note_on) & written_records(note_off))


# The pedals a key is let go under before the lift: damper and sostenuto.
PEDALS = {"damper": 64, "sostenuto": 66}


# The release write of the slew word `F16` and the value that holds instead of damping.
F16_WRITE, F16_HOLD = 0xC00B5FF8, 0x3F800000


def damps_at_lift(note_on: list[tuple[int, int, int]], lift: list[tuple[int, int, int]]) -> bool:
    """`True` when a pedal lift wrote a damping `F16` word to one of the note's own records.

    Other writes reach the records at a lift too, so any write is not enough here. Holds for
    the exponential release of grands and uprights.
    """
    own = note_records(note_on)
    return any(
        caller == F16_WRITE and value != F16_HOLD and record(a) in own for a, value, caller in lift
    )


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path)
    ap.add_argument("--ns4b", type=Path, required=True)
    ap.add_argument("--npno", required=True)
    ns = ap.parse_args(argv)
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import arm_keydown as kd
    import arm_piano_load as pl
    import arm_piano_resonance_voices as rv
    import arm_steady as ast
    from unicorn import UC_HOOK_CODE

    rig = kd.build_rig(ns.image, ns.sram, ns.cache)
    emu = rig.emu
    npno = pl.read_npno(ns.ns4b, ns.npno, limit=1 << 25)
    pl.LibraryStub({1: pl.device_image(npno, "Library.npno")}, pl.KIND_FULL).install(emu)
    pl.load_sound(emu, pl.managers(emu)[0], 1)
    pl.select_sound(emu, 1)
    pl.install_dsp_ready(emu)
    writes: list[tuple[int, int, int]] = []

    def on_write(*_) -> None:  # noqa: ANN002
        if emu.reg(0) == SMP_CHIP:
            writes.append((emu.reg(1), emu.reg(2), emu.reg(14)))

    def answer(*_) -> None:  # noqa: ANN002
        # The sample DSP's level read, which the emulator does not answer: a quiet voice.
        emu.write32(emu.read32(emu.reg(13)), rv.QUIET_WORD)
        emu.set_reg(15, rv.READ_RETURN)

    emu.uc.hook_add(UC_HOOK_CODE, answer, begin=rv.READ_CALL, end=rv.READ_CALL)
    emu.skip_instruction(rv.QUEUE_TAKE)
    emu.uc.hook_add(UC_HOOK_CODE, on_write, begin=DSP_WRITE, end=DSP_WRITE)
    rig.tick(2)
    blob = ast.snapshot(emu)
    first = npno[FIRST_UNDAMPED]
    failed = 0
    keys = sorted({60, first - 2, first - 1, first, first + 1, min(first + 6, 108)})
    for key in keys:
        ast.restore(emu, blob)
        emu.install_dsp_ports()
        ast.enable_real_timer(emu)
        writes.clear()
        rig.send(kd.note_on(key, 100))
        rig.tick(600)
        note_on = list(writes)
        rig.tick(400)
        writes.clear()
        rig.send(kd.note_off(key))
        rig.tick(400)
        got = damps(note_on, writes)
        ok = bool(note_records(note_on)) and got == (key < first)
        failed += not ok
        verdict = "ok" if ok else "DIFFERS"
        print(f"key {key} (first undamped {first}): {'damped' if got else 'rings on'} {verdict}")
    print(f"{len(keys) - failed}/{len(keys)} keys ok")
    # Under a pedal the release holds; the lift damps only the keys with a damper.
    lift_failed = 0
    for name, controller in PEDALS.items():
        for key in (60, first - 1, first, min(first + 6, 108)):
            ast.restore(emu, blob)
            emu.install_dsp_ports()
            ast.enable_real_timer(emu)
            writes.clear()
            rig.send(kd.note_on(key, 100))
            rig.tick(600)
            note_on = list(writes)
            rig.send(bytes([0xB0, controller, 127]))
            rig.tick(400)
            writes.clear()
            rig.send(kd.note_off(key))
            rig.tick(400)
            early = damps_at_lift(note_on, writes)
            writes.clear()
            rig.send(bytes([0xB0, controller, 0]))
            rig.tick(400)
            got = damps_at_lift(note_on, writes)
            ok = bool(note_records(note_on)) and not early and got == (key < first)
            lift_failed += not ok
            verdict = "ok" if ok else "DIFFERS"
            print(f"{name} lift, key {key}: {'damped' if got else 'rings on'} {verdict}")
    print(f"{8 - lift_failed}/8 pedal lifts ok")
    return 1 if failed or lift_failed else 0


if __name__ == "__main__":
    sys.exit(main())
