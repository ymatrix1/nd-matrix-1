"""The Pipe bank weights PNO core 1 receives, in units of the firmware's per drawbar step.

Reads the `pno1.msgs` of an `lle_engine_run --dump-msgs DIR` run and prints, for every wheel with a
weight, `wB / (1008 * 2^-23)`: the native engine's `velocity 127` model gives the drawbar level
(127 at position 8), the firmware gives `256 / 127` of it
(`docs/research/organ-pipe-b3-chain.md`).

    python tools/organ_pipe_weights.py DIR/pno1.msgs

Provenance: VERIFIED addresses `wB = 0x957DE + 0x5C * set + wheel` (`organ-weights.md` s2); the
words themselves stay in the local dump (D20, D128).
"""

from __future__ import annotations

import re
import struct
import sys
from pathlib import Path

WB_BASE = 0x957DE
SET_STRIDE = 0x5C
WHEELS = 92
#: `1008 * 2^-23`: `wB` per drawbar level at velocity 127.
STEP = 1008 / 2**23
_LINE = re.compile(r"--msg \d+:0x([0-9a-f]+)=0x([0-9a-f]+)")


def last_words(lines: list[str]) -> dict[int, int]:
    """Last value written to each address."""
    out = {}
    for line in lines:
        m = _LINE.match(line.strip())
        if m:
            out[int(m[1], 16)] = int(m[2], 16)
    return out


def bank_weights(words: dict[int, int], bank: int = 0) -> dict[int, float]:
    """Non-zero weights of one of the four sets as `wheel -> wB / STEP`."""
    base = WB_BASE + SET_STRIDE * bank
    out = {}
    for wheel in range(WHEELS):
        value = struct.unpack(">f", struct.pack(">I", words.get(base + wheel, 0)))[0]
        if value:
            out[wheel] = value / STEP
    return out


def main(argv: list[str] | None = None) -> int:
    args = sys.argv[1:] if argv is None else argv
    if len(args) != 1:
        print(__doc__)
        return 2
    words = last_words(Path(args[0]).read_text().splitlines())
    for bank in range(4):
        for wheel, units in bank_weights(words, bank).items():
            print(f"set {bank} wheel {wheel:2d}: {units:8.3f}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
