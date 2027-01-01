#!/usr/bin/env python3
"""The bend word the ARM sends a Synth layer for each pitch stick range and switch.

A factory `.ns4p` with the layer A pitch stick switch and range patched is recalled by the booted
firmware, a note is held and MIDI pitch bend values are sent; the word written to the layer A
common block (`DM(0xE02E8)`, semitones in Q8.24) is recorded. Evidence:
`docs/research/program-performance.md` section 5. The CSV holds numbers only.

    uv run --with unicorn python tools/arm_pstick_synth.py target/fw_unpacked/bank0_CODE.bin \
        target/fw_unpacked/bank0_SRAM.bin --eeprom target/oled/eeprom.bin \
        --program "target/programs/Program/Bank A/Smooth Lead.ns4p" \
        --out docs/research/data/pstick-synth-bend.csv

`--eeprom` can be the blank image of `make_program_eeprom.py - - PATH`. A boot takes about 40 s
per case. Needs `unicorn` and the unpacked v1.66 images.
"""

from __future__ import annotations

import argparse
import csv
from pathlib import Path

import arm_voice_mode as vm

# VERIFIED (run): layer A file bits (first bit, width) of a `.ns4p`: the payload positions of
# `cbin/program_perf.rs` plus the 48 byte header; `tools/tests/test_arm_pstick_synth.py`.
ENABLE_BIT = (3314, 1)
RANGE_BIT = (3315, 4)
# VERIFIED (run): layer A bend word, common block word 0.
BEND_WORD = 0xE02E8
VALUES = (0, 1024, 2048, 4096, 6144, 7168, 8192, 8320, 9216, 10240, 12288, 14336, 15360, 16383)
# `(switch, range index)`: the switch off once, then every range with it on.
CASES = ((0, 1), *((1, index) for index in range(10)))
FIELDS = ("enable", "range_index", "value", "semitones")


def patch(program: bytes, enable: int, range_index: int) -> bytes:
    """`program` with the layer A pitch stick switch and range index set (MSB first)."""
    out = bytearray(program)
    for (start, width), value in ((ENABLE_BIT, enable), (RANGE_BIT, range_index)):
        if not 0 <= value < 1 << width:
            raise ValueError(f"{value} does not fit {width} bits")
        for i in range(width):
            mask = 0x80 >> ((start + i) % 8)
            if value >> (width - 1 - i) & 1:
                out[(start + i) // 8] |= mask
            else:
                out[(start + i) // 8] &= ~mask & 0xFF
    return bytes(out)


def semitones(word: int) -> float:
    """A two's complement Q8.24 word."""
    return (word - (1 << 32) if word >> 31 else word) / (1 << 24)


def measure(code: Path, sram: Path, eeprom: bytes, program: bytes):  # pragma: no cover - firmware
    import arm_sy_voice as sv

    for enable, index in CASES:
        session, rig = vm.boot(code, sram, eeprom, patch(program, enable, index))
        emu = session.emu

        def step(data: bytes, ticks: int) -> int | None:
            emu.clear_messages()
            rig.send(data)
            found = None
            for _ in range(ticks):
                messages = [m for _, m in rig.tick(1)]
                emu.clear_messages()
                sv.pump(emu)
                messages += emu.messages
                emu.clear_messages()
                for m in messages:
                    if m.dm_word == BEND_WORD:
                        found = m.word2
            return found

        step(bytes([0x90, 60, 100]), 200)
        # the centre last: a word is only sent on a change
        for value in sorted(VALUES, key=lambda v: v == 8192):
            word = step(bytes([0xE0, value & 127, value >> 7]), 60)
            yield enable, index, value, "" if word is None else f"{semitones(word):.6f}"


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--eeprom", type=Path, required=True)
    ap.add_argument("--program", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    ns = ap.parse_args(argv)
    rows = measure(ns.image, ns.sram, ns.eeprom.read_bytes(), ns.program.read_bytes())
    with ns.out.open("w", newline="") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow(FIELDS)
        for row in rows:
            w.writerow(row)
            f.flush()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
