#!/usr/bin/env python3
"""`Piano String Res Level` as the ARM applies it, at levels other than 0 dB.

Loads a piano, writes the menu value, runs the retarget `0xC00C07D8` for timbre off and Soft and
reads the level word `0xC0539584`; then calls the level sum `0xC00C06D4` on chosen terms. Both are
compared with the law of `crates/nord-core/src/piano/resonance_voices/level.rs`
(`docs/research/piano-resonance-voices.md` s6).

    python tools/arm_piano_string_res_level.py <CODE> <SRAM> --cache target/keydown.snap \
        --ns4b "<backup>.ns4b" --npno "Piano/Upright/Felt Upright Lrg 6.2.npno"

Reads the local firmware only; prints derived numbers (never commit the firmware).
"""

from __future__ import annotations

import argparse
import math
import random
import struct
import sys
from pathlib import Path

RETARGET, LEVEL_SUM, LEVEL_WORD = 0xC00C07D8, 0xC00C06D4, 0xC0539584
# Layer core fields: menu dB, file dB, timbre offset dB.
MENU_DB, FILE_DB, TIMBRE_DB = 0x354, 0x358, 0x35C
SOFT_ACOUSTIC_MODE, SOFT_ACOUSTIC_DB = 0x19, -3
FILE_LEVEL_DB = 0x5CD  # signed byte of the `.npno` header
# Scratch RAM for the two argument structs.
SCRATCH = 0x90F00000
MAX_TERMS = 15
# The `1 / sqrt(n)` table the level sum reads (`[n]` at this address, built at boot).
SQRT_TABLE = 0xC0599950 + 0x44


def level_word(db: int) -> int:
    """The level word of the total dB value."""
    return int(10 ** (db / 20) * 2**23)


def struck_gain(terms: list[int], level: int) -> int:
    """The result of the level sum for Q23 `terms` under the level word `level`."""
    count = sum(1 for t in terms if t > 0)
    inv = int(2**23 / math.sqrt(min(count, MAX_TERMS))) if count else 0
    scaled = ((sum(terms) & 0xFFFFFFFF) * inv >> 23) * 3 >> 4
    return min(scaled * level >> 23, 0x7FFFFF)


def sqrt_table_terms(words: list[int]) -> int:
    """Entries of the `1 / sqrt(n)` table: `words[n]` is `floor(2^23 / sqrt(n))` from `n = 1`."""
    n = 1
    while n < len(words) and words[n] == int((1 << 23) / math.sqrt(n)):
        n += 1
    return n - 1


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path)
    ap.add_argument("--ns4b", type=Path, required=True)
    ap.add_argument("--npno", required=True)
    ap.add_argument("--runs", type=int, default=600)
    ns = ap.parse_args(argv)
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import arm_keydown as kd
    import arm_piano_load as pl
    import arm_steady as ast

    emu = kd.build_rig(ns.image, ns.sram, ns.cache).emu
    npno = pl.read_npno(ns.ns4b, ns.npno, limit=1 << 25)
    pl.LibraryStub({1: pl.device_image(npno, "Library.npno")}, pl.KIND_FULL).install(emu)
    pl.load_sound(emu, pl.managers(emu)[0], 1)
    pl.select_sound(emu, 1)
    pl.install_dsp_ready(emu)
    file_db = struct.unpack_from("<b", npno, FILE_LEVEL_DB)[0]
    layer = emu.read32(pl.CORE0)
    failed = 0
    emu.write32(SCRATCH + 0xC, pl.CORE0)
    for menu in range(-6, 7, 3):
        for mode in (0, SOFT_ACOUSTIC_MODE):
            emu.write32(pl.CORE0 + MENU_DB, menu & 0xFFFFFFFF)
            ast.call_preserving(emu, RETARGET, SCRATCH, mode, max_insns=20_000_000)
            got = emu.read32(LEVEL_WORD + 4 * layer)
            soft = SOFT_ACOUSTIC_DB if mode else 0
            want = level_word(menu + file_db + soft)
            failed += got != want
            print(f"menu {menu} file {file_db} mode {mode:#x}: word {got}, law {want}")
    rnd = random.Random(1)
    differs = 0
    for _ in range(ns.runs):
        terms = [rnd.randrange(1, 0x900000) for _ in range(rnd.randrange(1, 9))]
        level = level_word(rnd.randrange(-15, 7))
        emu.write32(SCRATCH + 4, layer)
        emu.write32(SCRATCH + 0x18, len(terms))
        for i, term in enumerate(terms):
            emu.write32(SCRATCH + 0x1C + 8 * i, term)
        emu.write32(LEVEL_WORD + 4 * layer, level)
        got = ast.call_preserving(emu, LEVEL_SUM, SCRATCH, max_insns=100_000)
        differs += got != struck_gain(terms, level)
    print(f"level sum: {ns.runs - differs}/{ns.runs} equal the law")
    table = [emu.read32(SQRT_TABLE + 4 * n) for n in range(MAX_TERMS + 2)]
    found = sqrt_table_terms(table)
    print(f"1/sqrt table: {found} entries equal floor(2^23 / sqrt(n)), expected {MAX_TERMS}")
    return 1 if failed or differs or found != MAX_TERMS else 0


if __name__ == "__main__":
    sys.exit(main())
