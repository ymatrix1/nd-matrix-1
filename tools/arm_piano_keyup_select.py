#!/usr/bin/env python3
"""ARM oracle for the key-up (release) record of a piano note (OS v1.66 literals).

Every point boots from the cached state, plays one note and releases it, so the voice slots are in
the same state each time. Per point it prints the position `p` the selector `0xC00A22B0` starts
from, the key-up record it ends on and the level word `F15` of the key-up voice.

    uv run --with unicorn python tools/arm_piano_keyup_select.py target/fw_unpacked/bank0_CODE.bin \
        target/fw_unpacked/bank0_SRAM.bin --cache target/keydown.snap \
        --ns4b ".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b" \
        --npno "Piano/Electric/EP1 Deep Timbre Lrg 6.1.npno" --note 60 --velocity 90

Findings: `docs/research/piano-dyncomp-soft-release.md` s5. Only derived numbers are printed.
"""

from __future__ import annotations

import argparse
import sys
from collections.abc import Iterator, Sequence
from dataclasses import dataclass
from itertools import product
from pathlib import Path

# VERIFIED (listing, OS v1.66): entry of the key-up selector and the point where it has its record.
SELECTOR = 0xC00A22B0
SELECTOR_DONE = 0xC00A2734
# VERIFIED (listing `0xC00A2440`, `0xC00A2414`): position field of the selector's argument, record
# table pointer of the sound object and the stride of one record in memory.
ARG_POSITION = 0x38
SOUND_RECORDS = 0x5894
RECORD_STRIDE = 100
# VERIFIED (run, `piano-string-res.md` s2): the String Res bit of the layer core.
CORE_STRING_RES = 0x2C7

CSV_HEADER = "sound,note,velocity,string_res,p,record,f15"


@dataclass(frozen=True)
class Point:
    note: int
    velocity: int
    string_res: int


def points(
    notes: Sequence[int], velocities: Sequence[int], string_res: Sequence[int]
) -> Iterator[Point]:
    """Every combination, notes outermost."""
    for note, velocity, state in product(notes, velocities, string_res):
        yield Point(note, velocity, state)


def record_index(pointer: int, base: int) -> int:
    """Index of the record at `pointer` in the table at `base`."""
    index, rest = divmod(pointer - base, RECORD_STRIDE)
    if rest or index < 0:
        raise ValueError(f"not a record pointer: {pointer:#x} (table {base:#x})")
    return index


def row(sound: str, point: Point, p: int | None, record: int | None, level: float | None) -> str:
    """One CSV line; empty fields when no key-up voice started."""

    def field(x: object) -> str:
        return "" if x is None else str(x)

    f15 = None if level is None else f"{round(level * (1 << 23)):#x}"
    name = sound.rsplit("/", 1)[-1].removesuffix(".npno")
    head = [name, point.note, point.velocity, point.string_res]
    return ",".join(field(x) for x in [*head, p, record, f15])


def run_point(ns: argparse.Namespace, library: bytes, point: Point) -> str:  # pragma: no cover
    import arm_keydown as kd
    import arm_piano_keyup as ku
    import arm_piano_load as pl

    rig = kd.build_rig(ns.image, ns.sram, ns.cache)
    emu = rig.emu
    pl.LibraryStub({1: library}, pl.KIND_FULL).install(emu)
    pl.load_sound(emu, pl.managers(emu)[0], 1)
    pl.select_sound(emu, 1)
    pl.install_dsp_ready(emu)
    rig.tick(2)
    emu.uc.mem_write(pl.CORE0 + CORE_STRING_RES, bytes([point.string_res]))
    ku.install_spin_skip(emu, [])
    seen: dict[str, int] = {}

    def entry(_uc, _address, _size, _user) -> None:  # noqa: ANN001
        arg = emu.reg(0)
        sound = emu.read32(emu.read32(arg + 4) + 4)
        seen["p"] = emu.read32(arg + ARG_POSITION)
        seen["base"] = emu.read32(sound + SOUND_RECORDS)

    def done(_uc, _address, _size, _user) -> None:  # noqa: ANN001
        seen["record"] = record_index(emu.reg(3), seen["base"])

    emu.uc.hook_add(emu._u.UC_HOOK_CODE, entry, begin=SELECTOR, end=SELECTOR)
    emu.uc.hook_add(emu._u.UC_HOOK_CODE, done, begin=SELECTOR_DONE, end=SELECTOR_DONE)
    rig.send(ku.midi_bytes("on", point.velocity, point.note))
    rig.tick(200)
    rig.send(ku.midi_bytes("off", 0, point.note))
    events = ku.events(ku.decode_writes(rig.tick(400)))
    level = next((e.level for e in events if e.kind == "start"), None)
    return row(ns.npno, point, seen.get("p"), seen.get("record"), level)


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - drives the firmware
    import arm_piano_load as pl

    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path)
    ap.add_argument("--ns4b", type=Path, required=True)
    ap.add_argument("--npno", required=True)
    ap.add_argument("--note", type=int, action="append")
    ap.add_argument("--velocity", type=int, action="append")
    ap.add_argument("--string-res", type=int, action="append", choices=(0, 1))
    ns = ap.parse_args(argv)
    library = pl.device_image(pl.read_npno(ns.ns4b, ns.npno), "Library.npno")
    print(CSV_HEADER)
    for point in points(ns.note or [60], ns.velocity or [90], ns.string_res or [1]):
        print(run_point(ns, library, point), flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
