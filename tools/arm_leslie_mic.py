#!/usr/bin/env python3
"""The DSP words the ARM writes for the rotary Mic Distance (`Close Mic`).

Runs `Edt_OrgCom_kLeslieMicDistance_revB` (edit `0xE0`, a Q16 value cell) through the two organ
clients of the settled firmware and prints the writes to the Leslie processor's words.

    uv run --with unicorn --with capstone python tools/arm_leslie_mic.py \\
        target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin \\
        --cache target/settled.snap
"""

from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path

EDIT_ID = 0xE0
#: The dispatcher clients of the organ part that answer this edit.
CLIENTS = (3, 9)
#: Speed words, re-sent by the rotor tick: not part of this edit.
SPEED_WORDS = (0xB2F25, 0xB2F26, 0xB2FA1)


def cell(value: int) -> int:
    """The Q16.16 value cell of a menu value."""
    return value << 16


def leslie_writes(messages: list) -> dict[int, float]:
    """`{DM word: f32 value}` of the writes to the Leslie processor's words."""
    return {
        m.dm_word: struct.unpack("<f", struct.pack("<I", m.word2))[0]
        for m in messages
        if 0xB2F00 <= m.dm_word < 0xB3000 and m.dm_word not in SPEED_WORDS
    }


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - firmware harness
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path, required=True)
    ns = ap.parse_args(argv)
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import arm_edit_capture as cap
    import fx_clients as fc

    emu, _ = fc.fx_snapshot(ns.image, ns.sram, ns.cache)
    for store in fc.stores_of(fc.find_units(emu), set(CLIENTS)):
        for value in (1, 0):
            during, after, error = cap.apply_value(
                emu, store.address, EDIT_ID, cell(value), 600_000
            )
            words = {hex(a): v for a, v in leslie_writes(during + after).items()}
            print(f"client {store.layer} value {value}: {words} {error}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
