#!/usr/bin/env python3
"""Checks that the Osc Ctrl knob word of the ARM becomes the stage words `s5` and `s17`.

    python tools/synth_shape_knob.py --image DIR/core2_sram.bin [--sharc-org PATH]

A `kOscCtrl` edit writes the float word `-0.5 + knob / 127` to `DM(0xE02EE)`
(`docs/research/synth-knob-laws.md`). The probe sends that word to the ORG core 2 oracle, presses a
key with no modulation, and compares `s5` (`DM(-5, I2)`, Shape saw) and `s17` (`DM(17, I2)`, Shape
triangle and square) with `knob / 127`. `docs/research/synth-shape-saw.md` s3. Only derived numbers
appear; the image stays local.
"""

from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))
import synth_adr_oracle as adr
import synth_cutoff_note_probe as probe

# VERIFIED (this probe): words of lane x of the voice frame.
S5, S17 = 0xC1F91, 0xC1FA7
# `DM(0xE02EE)` relative to `0xE0000`: common block word 6 of layer A.
MSG_KNOB = 0x2EE
KEY_PASS, PASSES, TOLERANCE = 1500, 3000, 1e-4


def bits(x: float) -> int:
    return struct.unpack("<I", struct.pack("<f", x))[0]


def value(word: int) -> float:
    return struct.unpack("<f", struct.pack("<I", word & 0xFFFFFFFF))[0]


def knob_message(knob: int) -> tuple[int, int, int]:
    """The `(pass, address, word)` message of a knob position `0..127`."""
    return 0, MSG_KNOB, bits(-0.5 + knob / 127.0)


def error(knob: int, s5: float, s17: float) -> float:
    """Worst absolute difference of the two words from `knob / 127`."""
    return max(abs(s5 - knob / 127.0), abs(s17 - knob / 127.0))


def run_knob(sharc_org: str, image: str, knob: int) -> float:  # pragma: no cover - needs firmware
    rows = adr.run_script(
        sharc_org,
        image,
        PASSES,
        msgs=[knob_message(knob)],
        pokes=[(KEY_PASS, adr.CONTROLLER, probe.voice_word(60))],
        bufs=[f"{S5:#x}:1:f32", f"{S17:#x}:1:f32"],
    )
    last = PASSES - 1
    return error(knob, value(rows[(last, 0)][0]), value(rows[(last, 1)][0]))


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--image", required=True)
    ap.add_argument("--sharc-org", default="target/release/sharc-org")
    ns = ap.parse_args(argv)
    worst = max(run_knob(ns.sharc_org, ns.image, knob) for knob in range(128))
    print(f"128 knob positions, s5 and s17 against knob / 127: worst error {worst:.2e}")
    return 0 if worst <= TOLERANCE else 1


if __name__ == "__main__":
    sys.exit(main())
