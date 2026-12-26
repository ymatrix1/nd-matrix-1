#!/usr/bin/env python3
"""The half pedal damping of the ARM of OS v1.66.

Releases a note with CC64 = 64 and compares the `F16` word of each of its voice records with the
decay table at `CODE + 0x52B8C8`, entry `key_code + offset`: the main voice takes offset 15 and
the added one 28 on the two-voice classes, a single-voice class takes 0 and the Clavinet holds.
Exits non-zero on any difference.

    uv run --with unicorn --with capstone python tools/arm_piano_half_pedal.py \
        target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin \
        --cache target/keydown.snap --ns4b <backup> \
        --npno "Piano/Grand/Velvet Grand Med 6.1.npno" [--note 36] [--strike-first]
"""

from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path

# VERIFIED (listing `0xC00B7244..0xC00B7298` and these runs): the table `F16 = -entry / 2^23` of
# `bank0_CODE` (OS v1.66), 101 entries indexed by a release code.
TABLE_AT = 0x52B8C8
ENTRIES = 101
CLASS_BYTE = 0x44
KEY_CODES = 0x238
TWO_VOICE_CLASSES = (1, 2, 3, 5, 6)
CLAVINET_CLASS = 4
# The added voice is record 80 and the main voice record 81 (run: their level words).
OFFSETS = {80: 28, 81: 15}
# `F16` of the 2.2 ms damping of an earlier voice, not the release under test.
DAMP_F16 = 0.979331374168396
DEFAULT_NOTES = (36, 60, 84)


def table(code_image: bytes) -> list[float]:
    """The `F16` value of every code."""
    words = struct.unpack(f"<{ENTRIES}i", code_image[TABLE_AT : TABLE_AT + 4 * ENTRIES])
    return [-w / 2**23 for w in words]


def expected(f16: list[float], sound_class: int, key_code: int) -> dict[int, float]:
    """`record -> F16` the release should write; `1.0` is a hold."""
    top = ENTRIES - 1
    if sound_class == CLAVINET_CLASS:
        return {80: 1.0}
    if sound_class not in TWO_VOICE_CLASSES:
        return {80: f16[min(key_code, top)]}
    return {record: f16[min(key_code + off, top)] for record, off in OFFSETS.items()}


def observed(events: list) -> dict[int, float]:
    """The last release or hold word of every record, the damping left out."""
    return {
        e.record: e.f16
        for e in events
        if e.kind in ("release", "hold") and abs(e.f16 - DAMP_F16) > 1e-9
    }


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI over the rig
    import arm_keydown as kd
    import arm_piano_keyup as ku
    import arm_piano_load as pl

    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path, nargs="?")
    ap.add_argument("--cache", type=Path)
    ap.add_argument("--ns4b", type=Path, required=True)
    ap.add_argument("--npno", required=True, action="append")
    ap.add_argument("--note", type=int, action="append")
    ap.add_argument(
        "--strike-first", action="store_true", help="press the pedal half after the note-on"
    )
    ns = ap.parse_args(argv)
    f16 = table(ns.image.read_bytes())
    failed = 0
    print("npno,note,class,key_code,got,want,ok")
    for name in ns.npno:
        raw = pl.read_npno(ns.ns4b, name)
        for note in ns.note or DEFAULT_NOTES:
            rig = kd.build_rig(ns.image, ns.sram, ns.cache)
            pl.LibraryStub({1: pl.device_image(raw, "Library.npno")}, pl.KIND_FULL).install(rig.emu)
            pl.load_sound(rig.emu, pl.managers(rig.emu)[0], 1)
            pl.select_sound(rig.emu, 1)
            pl.install_dsp_ready(rig.emu)
            rig.tick(2)
            ku.install_spin_skip(rig.emu, [])
            pedal, strike = bytes([0xB0, 64, 64]), bytes([0x90, note, 90])
            for message in (strike, pedal) if ns.strike_first else (pedal, strike):
                rig.send(message)
                rig.tick(100)
            rig.send(bytes([0x80, note, 0]))
            got = observed(ku.events(ku.decode_writes(rig.tick(800))))
            want = expected(f16, raw[CLASS_BYTE], raw[KEY_CODES + note])
            ok = got == want
            failed += not ok
            show = lambda d: " ".join(f"{r}:{v:.7f}" for r, v in sorted(d.items()))  # noqa: E731
            key_code = raw[KEY_CODES + note]
            print(f"{name},{note},{raw[CLASS_BYTE]},{key_code},{show(got)},{show(want)},{int(ok)}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
