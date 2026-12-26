#!/usr/bin/env python3
"""The 21 Farfisa registration words the ARM sends, from boot logs of programs.

`arm_bulk_tables.py capture --eeprom IMAGE` boots the firmware with a program in its store and
writes `boot_log.jsonl`. This tool reads those logs and prints, per log, the last value of each of
the 21 layer A words of the processor `0x122B85`, and one FNV-1a 64 fingerprint over all of them
in the order given. `organ::farfisa_tabs` pins that fingerprint: its law over the tables of the
user's OS update file must give the same words.

    python tools/arm_farfisa_tabs.py a0/boot_log.jsonl a8/boot_log.jsonl ...

Derived values of a local capture: keep the output out of the repository (D20, D128).
Evidence: `docs/research/organ-farfisa-tab-law.md`.
"""

from __future__ import annotations

import argparse
import json
import struct
import sys
from collections.abc import Iterable
from pathlib import Path

#: VERIFIED (capture): the words of the layer A registration, in address order.
ADDRESSES = (
    0xC2C2C, 0xC2C36, 0xC2C38, 0xC2C3C, 0xC2CC6, 0xC2CC7, 0xC2CC8, 0xC2CC9, 0xC2CCE, 0xC2CCF,
    0xC2CD0, 0xC2CD1, 0xC2CD2, 0xC2CD3, 0xC2D5A, 0xC2D5B, 0xC2D5E, 0xC2D76, 0xC2D77, 0xC2D78,
    0xC2D79,
)  # fmt: skip


def last_words(lines: Iterable[str]) -> dict[int, int]:
    """The last value of every word of [`ADDRESSES`] that the PNO chip received."""
    out: dict[int, int] = {}
    for line in lines:
        m = json.loads(line)
        address = int(m["dm"], 16)
        if m["chip"] == "PNO" and address in ADDRESSES:
            out[address] = int(m["w2"], 16)
    return out


def fnv1a64(data: bytes) -> int:
    h = 0xCBF29CE484222325
    for byte in data:
        h = ((h ^ byte) * 0x100000001B3) & 0xFFFF_FFFF_FFFF_FFFF
    return h


def packed(words: dict[int, int]) -> bytes:
    """The 21 words as little-endian bytes; a missing word is an error."""
    missing = [a for a in ADDRESSES if a not in words]
    if missing:
        raise ValueError(f"log has no write of {missing[0]:#x} ({len(missing)} missing)")
    return struct.pack(f"<{len(ADDRESSES)}I", *(words[a] for a in ADDRESSES))


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("logs", type=Path, nargs="+")
    ns = ap.parse_args(argv)
    everything = b""
    for log in ns.logs:
        with log.open(encoding="utf-8") as fh:
            words = last_words(fh)
        everything += packed(words)
        print(log, " ".join(f"{words[a]:#010x}" for a in ADDRESSES))
    print(f"fingerprint {fnv1a64(everything):#018x}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
