#!/usr/bin/env python3
"""The String Res voices of the ARM: reach the job `0xC00AE174` with its DSP input answered.

The job reads the level of all 114 sample voices back from the DSP (`0xC00B6BB0`, DM `0x92772..`)
before it builds resonance voices. The emulator does not answer that read, so the job never got
past it. This answers every such read with one chosen word, holds some keys, strikes one more and
counts what the job does with String Res on and off.

    python tools/arm_piano_string_res_voices.py <CODE> <SRAM> --cache target/keydown.snap \
        --ns4b "<backup>.ns4b" --npno "Piano/Grand/Velvet Grand Med 6.1.npno"

The answered level word is a stand-in, not a measured DSP value: counts and records show that the
path runs, not the levels the hardware would use. Reads the local firmware only; output is derived
numbers (never commit the firmware).
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

READ_CALL, READ_RETURN, QUEUE_TAKE = 0xC00B6BB0, 0xC00B6BB4, 0xC00B6B68
JOB, VOICE_BUILD, LEVEL_SUM = 0xC00AE174, 0xC00AEA94, 0xC00C06D4
# String Res as the note-on and the job's gate read it (layer core bytes, D1373).
STRING_RES_FLAGS = (0x2C7, 0x352)
# VERIFIED (run): a word the job takes for a quiet voice; `0x00ec00ec` (louder) stops the walk.
QUIET_WORD = 0x009C009C


def summary(reads: int, builds: int, sums: int, starts: list[int]) -> str:
    """One report line of a strike."""
    return (
        f"{reads} level reads, {builds} voice builds, {sums} level sums, "
        f"{len(starts)} voice starts on records {sorted(starts)}"
    )


def prepare(ns: argparse.Namespace, level_word: int):  # noqa: ANN201  # pragma: no cover
    """Booted rig with `ns.npno` loaded and the level read answered with `level_word`.

    Returns `(rig, counts, restore)`: `counts` of jobs, reads, voice builds and level sums, and
    `restore(snapshot, string_res)`, which goes back to a snapshot with String Res set.
    """
    import arm_keydown as kd
    import arm_piano_load as pl
    import arm_steady as ast
    from unicorn import UC_HOOK_CODE

    rig = kd.build_rig(ns.image, ns.sram, ns.cache)
    emu = rig.emu
    npno = pl.read_npno(ns.ns4b, ns.npno, limit=1 << 25)
    pl.LibraryStub({1: pl.device_image(npno, "Library.npno")}, pl.KIND_FULL).install(emu)
    pl.load_sound(emu, pl.managers(emu)[0], 1)
    pl.select_sound(emu, 1)
    pl.install_dsp_ready(emu)
    counts = {"reads": 0, "builds": 0, "sums": 0, "jobs": 0}

    def count(key: str):  # noqa: ANN202
        def hook(*_) -> None:  # noqa: ANN002
            counts[key] += 1

        return hook

    def answer(*_) -> None:  # noqa: ANN002
        counts["reads"] += 1
        emu.write32(emu.read32(emu.reg(13)), level_word)
        emu.set_reg(15, READ_RETURN)

    emu.uc.hook_add(UC_HOOK_CODE, answer, begin=READ_CALL, end=READ_CALL)
    emu.skip_instruction(QUEUE_TAKE)
    for key, address in (("jobs", JOB), ("builds", VOICE_BUILD), ("sums", LEVEL_SUM)):
        emu.uc.hook_add(UC_HOOK_CODE, count(key), begin=address, end=address)
    rig.tick(2)

    def restore(blob: bytes, string_res: int) -> None:
        ast.restore(emu, blob)
        emu.install_dsp_ports()
        ast.enable_real_timer(emu)
        for offset in STRING_RES_FLAGS:
            emu.uc.mem_write(pl.CORE0 + offset, bytes([string_res]))

    return rig, counts, restore


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path)
    ap.add_argument("--ns4b", type=Path, required=True)
    ap.add_argument("--npno", required=True)
    ap.add_argument("--held", type=int, nargs="+", default=[48, 52, 55])
    ap.add_argument("--strike", type=int, default=72)
    ap.add_argument("--level-word", type=lambda v: int(v, 0), default=QUIET_WORD)
    ns = ap.parse_args(argv)
    import arm_keydown as kd
    import arm_piano_keyup as ku
    import arm_steady as ast

    rig, counts, restore = prepare(ns, ns.level_word)
    emu = rig.emu
    blob = ast.snapshot(emu)
    for string_res in (1, 0):
        restore(blob, string_res)
        for note in ns.held:
            rig.send(kd.note_on(note, 90))
            rig.tick(150)
        counts.update(dict.fromkeys(counts, 0))
        rig.send(kd.note_on(ns.strike, 100))
        events = ku.events(ku.decode_writes(rig.tick(400)))
        started = [e for e in events if e.kind == "start"]
        print("  levels:", [(e.record, e.level) for e in started])
        starts = [e.record for e in started]
        print(
            f"String Res {string_res}: job {counts['jobs']}, "
            + summary(counts["reads"], counts["builds"], counts["sums"], starts)
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
