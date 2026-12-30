#!/usr/bin/env python3
"""ARM oracle for piano Unison and Dyn Comp: apply the edit id, play a note, read the DSP words.

The edit id goes through the real handler of the piano value store, then a MIDI note-on arrives
over UART2. For each case the tool records the voice step words (`SMP DM 0x9251D` / `0x92529`,
Q0.32), the voice level words (`0x9251E` / `0x9252A`, float) and the voice pan pairs (two
consecutive words whose value is one of the three pan constants).

    uv run --with unicorn --with capstone python tools/arm_piano_unison.py \
        target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin \
        --cache target/keydown.snap --ns4b "<backup>.ns4b" \
        --npno "Piano/Grand/Velvet Grand Med 6.1.npno" --notes 60,62,96 --values 0,1,2,3

`--note-off` also lets the key go and records the step and pan words of the key-up voice (the
`key_up` entry of each row).

`--edit dyncomp` runs `Edt_Pno_kDynComp` instead. `docs/research/piano-unison.md` has the results.
"""

from __future__ import annotations

import argparse
import json
import struct
import sys
from pathlib import Path

EDIT_UNISON = 0x15D
EDIT_DYN_COMP = 0x15E
STEP_WORDS = (0x9251D, 0x92529)
LEVEL_WORDS = (0x9251E, 0x9252A)
PAN_VALUES = (0x70000000, 0x5A000000, 0x26000000)


def step_ratios(words: list[tuple[int, int]]) -> list[float]:
    """Voice step ratios in the order the voices were sent."""
    return [value / 2**32 for address, value in words if address in STEP_WORDS]


def levels(words: list[tuple[int, int]]) -> list[float]:
    """Voice level floats in the order the voices were sent."""
    return [
        struct.unpack("<f", struct.pack("<I", value))[0]
        for address, value in words
        if address in LEVEL_WORDS
    ]


def pan_pairs(words: list[tuple[int, int]]) -> list[tuple[int, int]]:
    """`(first, second)` pan words (top byte) of each voice, in send order."""
    pairs = []
    index = 0
    while index + 1 < len(words):
        (address, first), (next_address, second) = words[index], words[index + 1]
        if next_address == address + 1 and first in PAN_VALUES and second in PAN_VALUES:
            pairs.append((first >> 24, second >> 24))
            index += 2
        else:
            index += 1
    return pairs


def pan_targets(words: list[tuple[int, int]]) -> list[tuple[int, int]]:
    """`(record, field)` of every pan word among `(address, value)` messages: the SMP voice record
    fields the words land in (19 and 20 are the gain multipliers `F19` / `F20`)."""
    import arm_smp_slew_init as si

    hits = (si.decode(address & 0xFFFFFFF) for address, value in words if value in PAN_VALUES)
    return [hit for hit in hits if hit is not None]


def key_up(msgs) -> dict:  # noqa: ANN001
    """Step ratios and pan pairs of the voices a note-off starts, from its `(tick, msg)` list."""
    words = [(m.word1 & 0xFFFFFFF, m.word2) for _, m in msgs]
    return {"steps": step_ratios(words), "pans": pan_pairs(words)}


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - drives the firmware
    import arm_edit_capture as ec
    import arm_keydown as kd
    import arm_piano_keyup as ku
    import arm_piano_load as pl
    import arm_steady as ast

    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path)
    ap.add_argument("--ns4b", type=Path, required=True)
    ap.add_argument("--npno", required=True)
    ap.add_argument("--edit", choices=["unison", "dyncomp"], default="unison")
    ap.add_argument("--notes", default="60")
    ap.add_argument("--values", default="0,1,2,3")
    ap.add_argument("--velocity", type=int, default=90)
    ap.add_argument("--note-off", action="store_true", help="also record the key-up voice")
    ns = ap.parse_args(argv)
    edit = EDIT_UNISON if ns.edit == "unison" else EDIT_DYN_COMP
    rig = kd.build_rig(ns.image, ns.sram, ns.cache)
    emu = rig.emu
    library = pl.device_image(pl.read_npno(ns.ns4b, ns.npno), "Library.npno")
    pl.LibraryStub({1: library}, pl.KIND_FULL).install(emu)
    pl.load_sound(emu, pl.managers(emu)[0], 1)
    pl.select_sound(emu, 1)
    pl.install_dsp_ready(emu)
    rig.tick(2)
    if ns.note_off:
        ku.install_spin_skip(emu, [])
    store = next(s for s in ec.find_stores(emu) if s.kind == "piano")
    base = ast.snapshot(emu)
    for value in (int(v) for v in ns.values.split(",")):
        ast.restore(emu, base)
        ec.apply_value(emu, store.address, edit, value, window=1000)
        rig.tick(20)
        applied = ast.snapshot(emu)
        for note in (int(n) for n in ns.notes.split(",")):
            ast.restore(emu, applied)
            rig.send(kd.note_on(note, ns.velocity))
            words = [(m.word1, m.word2) for _, m in rig.tick(300)]
            row = {
                "value": value,
                "note": note,
                "velocity": ns.velocity,
                "steps": step_ratios(words),
                "levels": levels(words),
                "pans": pan_pairs(words),
                "pan_targets": pan_targets(words),
            }
            if ns.note_off:
                rig.send(ku.midi_bytes("off", 0, note))
                row["key_up"] = key_up(rig.tick(2000))
            print(json.dumps(row), flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
