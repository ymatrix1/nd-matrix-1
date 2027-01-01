#!/usr/bin/env python3
"""Whether the Organ and Piano pitch stick switches route the stick on the ARM.

A sounding Organ program (its `.ns4p` switch bit patched, recalled by the booted firmware) and a
sounding Piano library voice (`Edt_Pno_kPStickEnable` written to the value cell) receive MIDI
pitch bend; each row counts the DSP words that follow the stick. Evidence:
`docs/research/program-performance.md` section 5. The CSV holds counts only.

    uv run --with unicorn python tools/arm_pstick_route.py target/fw_unpacked/bank0_CODE.bin \
        target/fw_unpacked/bank0_SRAM.bin --eeprom target/oled/eeprom.bin \
        --program "target/programs/Program/Bank A/B3 Chords n Solo.ns4p" \
        --ns4b ".reference/<backup>.ns4b" --out docs/research/data/pstick-route.csv

Needs `unicorn` and the unpacked v1.66 images.
"""

from __future__ import annotations

import argparse
import csv
from pathlib import Path

import arm_voice_mode as vm

# VERIFIED (run): the Organ pitch stick switch bit of a `.ns4p` (payload organ section bit 76 of
# `cbin/program_perf.rs` plus the 48 byte header), `tools/tests/test_arm_pstick_route.py`.
ORGAN_BIT = 820
PIANO = "Piano/Grand/Velvet Grand Med 6.1.npno"
VALUES = (16383, 12288, 4096, 0)
FIELDS = ("section", "enable", "value", "words_following")


def patch_organ(program: bytes, enable: int) -> bytes:
    """`program` with the Organ pitch stick switch set to `enable`."""
    out = bytearray(program)
    mask = 0x80 >> (ORGAN_BIT % 8)
    if enable:
        out[ORGAN_BIT // 8] |= mask
    else:
        out[ORGAN_BIT // 8] &= ~mask & 0xFF
    return bytes(out)


def followers(messages, idle: set[tuple[int, int]]) -> int:
    """DSP addresses written with a word the idle traffic does not carry."""
    return len({m.dm_word for m in messages if (m.dm_word, m.word2) not in idle})


def organ(code: Path, sram: Path, eeprom: bytes, program: bytes):  # pragma: no cover - firmware
    import arm_sy_voice as sv

    for enable in (0, 1):
        session, rig = vm.boot(code, sram, eeprom, patch_organ(program, enable))
        emu = session.emu

        def step(data: bytes, ticks: int) -> list:
            emu.clear_messages()
            if data:
                rig.send(data)
            out = []
            for _ in range(ticks):
                out += [m for _, m in rig.tick(1)]
                emu.clear_messages()
                sv.pump(emu)
                out += emu.messages
                emu.clear_messages()
            return out

        step(bytes([0x90, 60, 100]), 200)
        idle = {(m.dm_word, m.word2) for m in step(b"", 200)}
        for value in VALUES:
            messages = step(bytes([0xE0, value & 127, value >> 7]), 60)
            yield "organ", enable, value, followers(messages, idle)


def piano(code: Path, sram: Path, ns4b: Path):  # pragma: no cover - firmware
    import arm_control_laws as cl
    import arm_edit_capture as ec
    import arm_keydown as kd

    write = ec.apply_value
    for enable in (0, 1):
        rig = kd.build_rig(code, sram, None)
        rig.tick(3)
        ec.apply_value = lambda emu, at, i, v, en=enable: write(
            emu, at, i, en if i == cl.PSTICK_ENABLE_ID else v
        )
        try:
            cl.load_piano(rig, ns4b, PIANO)
        finally:
            ec.apply_value = write
        rig.send(bytes([0x90, 60, 90]))
        rig.tick(200)
        for value in VALUES:
            rig.send(bytes([0xE0, value & 127, value >> 7]))
            word = cl.last_word(rig.tick(30), cl.STEP_DM)
            yield "piano", enable, value, int(word is not None)


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--eeprom", type=Path, required=True)
    ap.add_argument("--program", type=Path, required=True)
    ap.add_argument("--ns4b", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    ns = ap.parse_args(argv)
    eeprom, program = ns.eeprom.read_bytes(), ns.program.read_bytes()
    with ns.out.open("w", newline="") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow(FIELDS)
        w.writerows(organ(ns.image, ns.sram, eeprom, program))
        w.writerows(piano(ns.image, ns.sram, ns.ns4b))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
