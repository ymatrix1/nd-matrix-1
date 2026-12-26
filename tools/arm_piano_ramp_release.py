#!/usr/bin/env python3
"""The timed-ramp piano release on the ARM (release type 1, Soft Release off).

The ARM reads the voice gain `L` back from the sample DSP before it writes the release
(`0xC00B6318`), which the emulator does not answer: without it the release never ends. This hooks
that read with a chosen `L`, sends note-on and note-off over UART2 and reports the written step
`F11` of every voice against `-(L // n)` in Q23. It also checks the time table
`0xC0283C48` against the
formula the engine uses (`piano/ramp_release.rs`), so no word of the table is stored.

    python tools/arm_piano_ramp_release.py <CODE> <SRAM> --cache target/keydown.snap \
        --ns4b "<backup>.ns4b" --npno "Piano/Digital/DX RubbaTines Lrg 6.0.npno"

Reads the local firmware only; output is derived numbers (never commit the firmware).
"""

from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path

TABLE = 0xC0283C48
CODES = 101
READ_CALL, READ_RETURN = 0xC00B6318, 0xC00B631C
# The queue take before the read, which nothing in the harness would give.
QUEUE_TAKE = 0xC00B62D0
F_STEP = 11


def ramp_time_us(code: int) -> int:
    """`1000 * 10^(code / 20)` rounded to 100 us (codes above 100 read as 100)."""
    return round(1000 * 10 ** (min(code, CODES - 1) / 20) / 100) * 100


def ramp_updates(code: int) -> int:
    """The number of updates of the ramp: `(t / 100 * 2205) / 1000`, truncated."""
    return max(1, ramp_time_us(code) // 100 * 2205 // 1000)


def step_word(level: float, updates: int) -> float:
    """The `F11` the ARM writes: `-(L // n)` in Q23."""
    return -((int(level * (1 << 23)) // updates) / (1 << 23))


def steps_match(steps: list[float], want: float) -> bool:
    """At least one step was written and every one equals `want`."""
    return bool(steps) and all(s == want for s in steps)


def table_mismatches(code: bytes, base: int = 0xC0000000) -> list[int]:
    """Codes whose table word differs from `ramp_time_us`."""
    words = struct.unpack_from(f"<{CODES}I", code, TABLE - base)
    return [i for i, word in enumerate(words) if word != ramp_time_us(i)]


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path)
    ap.add_argument("--ns4b", type=Path, required=True)
    ap.add_argument("--npno", required=True)
    ap.add_argument("--notes", type=int, nargs="+", default=[36, 60, 84])
    ap.add_argument("--level", type=float, default=0.5, help="gain the DSP read answers")
    ns = ap.parse_args(argv)
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import arm_keydown as kd
    import arm_piano_keyup as ku
    import arm_piano_load as pl
    import arm_steady as ast
    from unicorn import UC_HOOK_CODE

    bad = table_mismatches(ns.image.read_bytes())
    print(f"table codes that differ from the formula: {bad}")
    rig = kd.build_rig(ns.image, ns.sram, ns.cache)
    emu = rig.emu
    npno = pl.read_npno(ns.ns4b, ns.npno, limit=1 << 25)
    pl.LibraryStub({1: pl.device_image(npno, "Library.npno")}, pl.KIND_FULL).install(emu)
    pl.load_sound(emu, pl.managers(emu)[0], 1)
    pl.select_sound(emu, 1)
    pl.install_dsp_ready(emu)
    reads: list[int] = []

    def answer(_uc, *_) -> None:  # noqa: ANN001
        reads.append(emu.reg(2))
        out = emu.read32(emu.reg(13))
        emu.write32(out, struct.unpack("<I", struct.pack("<f", ns.level))[0])
        emu.set_reg(15, READ_RETURN)

    emu.uc.hook_add(UC_HOOK_CODE, answer, begin=READ_CALL, end=READ_CALL)
    emu.skip_instruction(QUEUE_TAKE)
    rig.tick(2)
    blob = ast.snapshot(emu)
    codes = npno[0x238:0x2B8]
    failed: list[int] = []
    for note in ns.notes:
        ast.restore(emu, blob)
        reads.clear()
        rig.send(kd.note_on(note, 90))
        rig.tick(60)
        rig.send(kd.note_off(note))
        writes = ku.decode_writes(rig.tick(200))
        steps = [
            ku.as_float(w.word) for w in writes if w.field == F_STEP and ku.as_float(w.word) < 0
        ]
        want = ramp_updates(codes[note])
        word = step_word(ns.level, want)
        if not steps_match(steps, word):
            failed.append(note)
        equal = sum(s == word for s in steps)
        print(f"note {note}: code {codes[note]}, n {want}: {equal} of {len(steps)} steps equal")
    print(f"notes without the expected steps: {failed}")
    return 1 if bad or failed else 0


if __name__ == "__main__":
    sys.exit(main())
