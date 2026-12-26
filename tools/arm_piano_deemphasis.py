#!/usr/bin/env python3
"""The de-emphasis row of every piano sound, on the ARM (`piano/deemphasis.rs`).

Each factory `.npno` is loaded and selected through the firmware's own methods
(`arm_piano_load`). Reported: header byte `0xB5`, the row the piano core then holds
(`[obj + 0x64]`) and the five words sent for section 0 of the layer filter (DM `0xB2073..`).
`--patch N` writes `N` into the byte first, to show that the core follows it.

    python tools/arm_piano_deemphasis.py <CODE> <SRAM> --cache target/keydown.snap \
        --ns4b "<backup>.ns4b" [--npno "Piano/Grand/Velvet Grand Med 6.1.npno"] [--patch 2]

Exits 1 when a core differs from its byte or the words differ from the row's. Reads the local
firmware only; output is derived numbers (never commit the firmware).
"""

from __future__ import annotations

import argparse
import sys
import zipfile
from pathlib import Path

ROW_BYTE = 0xB5
# The piano core object of layer A in the settled snapshot (`arm_piano_timbre`, the first object
# the `kEq` retarget visits).
CORE_OBJECT = 0x90BF5BA0
ROW_FIELD = 0x64
SECTION0 = 0xB2073
ZERO, ONE, NEG_ZERO = 0, 0x3F800000, 0x80000000


def expected_words(row: int) -> list[int] | None:
    """`(b0, b1, a1, b2, a2)` of a row, `None` for a row the port does not know."""
    rows = {
        0: [ONE, ZERO, ZERO, ZERO, ZERO],
        1: [0x3EBACD9F, ZERO, 0x3F229931, ZERO, NEG_ZERO],
        2: [0x3E86CB53, ZERO, 0x3F3C9A56, ZERO, NEG_ZERO],
    }
    return rows.get(row)


def words_match(sent: list[int | None], row: int) -> bool:
    """The words sent equal the row's; row 0 may also send nothing (it is already unity)."""
    want = expected_words(row)
    return want is not None and (sent == want or (row == 0 and sent == [None] * 5))


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path)
    ap.add_argument("--ns4b", type=Path, required=True)
    ap.add_argument("--npno", action="append", help="archive member (default: every piano)")
    ap.add_argument("--patch", type=int, choices=range(3), help="write this into byte 0xB5")
    ns = ap.parse_args(argv)
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import arm_keydown as kd
    import arm_piano_load as pl
    import arm_steady as ast

    with zipfile.ZipFile(ns.ns4b) as archive:
        names = ns.npno or sorted(n for n in archive.namelist() if n.endswith(".npno"))
    files = []
    for name in names:
        raw = bytearray(pl.read_npno(ns.ns4b, name, limit=1 << 25))
        if ns.patch is not None:
            raw[ROW_BYTE] = ns.patch
        files.append(bytes(raw))
    rig = kd.build_rig(ns.image, ns.sram, ns.cache)
    emu = rig.emu
    images = {i + 1: pl.device_image(raw, "Library.npno") for i, raw in enumerate(files)}
    pl.LibraryStub(images, pl.KIND_FULL).install(emu)
    blob = ast.snapshot(emu)
    bad = 0
    for i, (name, raw) in enumerate(zip(names, files, strict=True)):
        ast.restore(emu, blob)
        emu.install_dsp_ports()
        ast.enable_real_timer(emu)
        pl.load_sound(emu, pl.managers(emu)[0], i + 1)
        pl.select_sound(emu, i + 1)
        pl.install_dsp_ready(emu)
        sent = list(emu.messages)
        for _ in range(10):
            sent += [m for _, m in rig.tick(100)]
        last = {m.word1: m.word2 for m in sent}
        row = emu.read32(CORE_OBJECT + ROW_FIELD)
        words = [last.get(SECTION0 + k) for k in range(5)]
        ok = row == raw[ROW_BYTE] and words_match(words, row)
        bad += not ok
        verdict = "ok" if ok else "DIFFERS"
        print(f"{name.split('/')[-1]}: byte {raw[ROW_BYTE]}, core {row}, {verdict}", flush=True)
    print(f"{len(names)} files, {bad} differ")
    return 1 if bad or not names else 0


if __name__ == "__main__":
    sys.exit(main())
