#!/usr/bin/env python3
"""The level words of the ARM under each Dyn Comp setting, at note-on and at key-up.

Sets the layer core byte `+0x20` (1 is Off, 2 to 4 are Dyn Comp 1 to 3), strikes one note at
several velocities from the same snapshot and prints the Q23 level words of the voices. The words
are the expectations of the Rust tests `dyn_comp_levels_equal_the_arm` and
`key_up_under_dyn_comp_equals_the_arm` (`docs/research/piano-dyncomp-soft-release.md` s6).

    python tools/arm_piano_dyn_comp_levels.py <CODE> <SRAM> --cache target/keydown.snap \
        --ns4b "<backup>.ns4b" --npno "Piano/Grand/Velvet Grand Med 6.1.npno" --note 60

Reads the local firmware only; prints derived numbers (never commit the firmware).
"""

from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path

DYN_COMP_BYTE = 0x20
# VERIFIED (run, smp-slew s6): the level word of the two voice blocks.
LEVEL_WORDS = (0x9251E, 0x9252A)
VELOCITIES = (1, 40, 64, 100, 127)


def core_byte(setting: int) -> int:
    """The layer core byte of Dyn Comp `0..=3`."""
    return setting + 1


def parse_velocities(text: str) -> tuple[int, ...]:
    """`1,40,127` as MIDI note-on velocities."""
    values = tuple(int(v) for v in text.split(","))
    if any(not 1 <= v <= 127 for v in values):
        raise ValueError(f"velocities are 1..127, not {text}")
    return values


def q23(word: int) -> int:
    """The Q23 level of a float word."""
    return round(struct.unpack("<f", struct.pack("<I", word & 0xFFFFFFFF))[0] * (1 << 23))


def levels(writes: list) -> list[int]:
    """Level words of the voice blocks among decoded writes, in order."""
    return [q23(w.word) for w in writes if w.record < 0 and w.field in LEVEL_WORDS]


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path)
    ap.add_argument("--ns4b", type=Path, required=True)
    ap.add_argument("--npno", required=True)
    ap.add_argument("--note", type=int, default=60)
    ap.add_argument("--velocities", type=parse_velocities, default=VELOCITIES)
    ns = ap.parse_args(argv)
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import arm_keydown as kd
    import arm_piano_keyup as ku
    import arm_piano_load as pl
    import arm_steady as ast

    rig = kd.build_rig(ns.image, ns.sram, ns.cache)
    emu = rig.emu
    npno = pl.read_npno(ns.ns4b, ns.npno, limit=1 << 25)
    pl.LibraryStub({1: pl.device_image(npno, "Library.npno")}, pl.KIND_FULL).install(emu)
    pl.load_sound(emu, pl.managers(emu)[0], 1)
    pl.select_sound(emu, 1)
    pl.install_dsp_ready(emu)
    rig.tick(2)
    blob = ast.snapshot(emu)
    for velocity in ns.velocities:
        on_row, off_row = [], []
        for setting in range(4):
            ast.restore(emu, blob)
            emu.install_dsp_ports()
            ast.enable_real_timer(emu)
            ku.install_spin_skip(emu, [])
            emu.uc.mem_write(pl.CORE0 + DYN_COMP_BYTE, bytes([core_byte(setting)]))
            rig.send(kd.note_on(ns.note, velocity))
            on_row.append(levels(ku.decode_writes(rig.tick(150))))
            rig.send(kd.note_off(ns.note))
            off_row.append(levels(ku.decode_writes(rig.tick(300))))
        print(f"velocity {velocity}: note-on {on_row} key-up {off_row}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
