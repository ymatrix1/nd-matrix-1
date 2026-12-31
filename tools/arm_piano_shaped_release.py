#!/usr/bin/env python3
"""The shaped release words of the ARM of OS v1.66 against its two tables.

Plays a key release of shaped-type factory sounds and compares the `F14` and `F12` words the ARM
writes with entry `code` of the tables at `CODE + 0x2AE154` and `+ 0x2AE21C`, `code` being the
sound's per-key release code. Exits non-zero on any difference.

    uv run --with unicorn --with capstone python tools/arm_piano_shaped_release.py \
        target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin \
        --cache target/keydown.snap --ns4b <backup> \
        --npno "Piano/Electric/EP1 Deep Timbre Lrg 6.1.npno" [--note 36 --note 60]

`--octave N` sets the piano layer's Octave Shift first (`Edt_Pno_kOctaveShift`, through the edit
handler); the code is then the one of the sounding key, `note + 12 N`.
"""

from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path

# VERIFIED (listing `0xC00B602C..0xC00B6110` and these runs): byte offsets of the two tables in
# `bank0_CODE` of OS v1.66 and their length.
A_AT = 0x2AE154
B_AT = 0x2AE21C
CODES = 50
KEY_CODES = 0x238
EDIT_OCTAVE = 0x14E
# The `F16` of the 2.2 ms damping of an earlier voice, not the release under test.
DAMP_F16 = 0.979331374168396
DEFAULT_NOTES = (36, 60, 84)


def table(code_image: bytes, at: int) -> tuple[int, ...]:
    """The 50 words of one table."""
    return struct.unpack(f"<{CODES}i", code_image[at : at + 4 * CODES])


def expected_words(a: tuple[int, ...], b: tuple[int, ...], code: int) -> tuple[float, float]:
    """`(F14, F12)` of a key code: Q23 words, `F12` negated."""
    return a[code] / 2**23, -b[code] / 2**23


def release_words(events: list) -> list[tuple[float, float]]:
    """`(F14, F12)` of the release and hold events of the note-off, the damping left out."""
    return [
        (e.f14, e.f12)
        for e in events
        if e.kind in ("release", "hold") and abs(e.f16 - DAMP_F16) > 1e-9
    ]


def sounding_key(note: int, octave: int) -> int:
    """The key a note plays under an octave shift."""
    return min(max(note + 12 * octave, 0), 127)


def matches(words: list[tuple[float, float]], want: tuple[float, float]) -> bool:
    return bool(words) and all(w == want for w in words)


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI over the rig
    import arm_edit_capture as ec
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
    ap.add_argument("--octave", type=int, default=0, choices=[-1, 0, 1])
    ns = ap.parse_args(argv)
    code_image = ns.image.read_bytes()
    a, b = table(code_image, A_AT), table(code_image, B_AT)
    failed = 0
    print("npno,note,key_code,f14,f12,ok,code_of_the_struck_key")
    for name in ns.npno:
        raw = pl.read_npno(ns.ns4b, name)
        for note in ns.note or DEFAULT_NOTES:
            rig = kd.build_rig(ns.image, ns.sram, ns.cache)
            pl.LibraryStub({1: pl.device_image(raw, "Library.npno")}, pl.KIND_FULL).install(rig.emu)
            pl.load_sound(rig.emu, pl.managers(rig.emu)[0], 1)
            pl.select_sound(rig.emu, 1)
            pl.install_dsp_ready(rig.emu)
            rig.tick(2)
            if ns.octave:
                store = next(s for s in ec.find_stores(rig.emu) if s.kind == "piano")
                ec.apply_value(rig.emu, store.address, EDIT_OCTAVE, ns.octave << 16, window=1000)
                rig.tick(20)
            ku.install_spin_skip(rig.emu, [])
            rig.send(bytes([0x90, note, 90]))
            rig.tick(200)
            rig.send(bytes([0x80, note, 0]))
            words = release_words(ku.events(ku.decode_writes(rig.tick(300))))
            key_code = raw[KEY_CODES + sounding_key(note, ns.octave)]
            ok = key_code < CODES and matches(words, expected_words(a, b, key_code))
            failed += not ok
            got = words[0] if words else (None, None)
            print(f"{name},{note},{key_code},{got[0]},{got[1]},{int(ok)},{raw[KEY_CODES + note]}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
