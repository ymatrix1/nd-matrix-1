#!/usr/bin/env python3
"""The note-on flags and offsets the ARM sends for the FM strip types 49..53.

`synth/fw_fm/phases.rs` computes them; this tool captures what the firmware sends with the strip
apply `0xC01CE7D8` (strip `+0xA4` = `FM-I`, `+0xA8` = wave) and prints the fingerprint that the
test `flags_and_offsets_keep_the_fingerprint_of_the_arm_run` expects
(`docs/research/fm-banks-1-2.md` s11). Nothing is written to disk (D128). Needs the local v1.66
ARM images and takes several minutes:

    uv run --with unicorn --with capstone python tools/synth_fm_phases.py \\
        target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin \\
        --cache target/settled.snap
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))

TYPES = (49, 50, 51, 52, 53)
# `(strip +0xA4, waves)`: 25 `FM-H` and 61 `FM-I` waves.
BANKS = ((0, 25), (1, 61))
# VERIFIED (run, this tool): the three DSP cores that get the words, in voice record order.
CORES = (("PNO", 2), ("ORG", 1), ("ORG", 2))
FLAGS_AT, OFFSETS_AT, END = 0xC1B2A, 0xC1C4A, 0xC1E00
VOICES, VOICE_STRIDE, OPERATORS = 16, 0x18, 4
FNV_SEED, FNV_PRIME = 0xCBF29CE484222325, 0x100000001B3


def wave_word(a4: int, wave: int) -> int:
    """Strip `+0xA8` of a wave (`partial_words` of the engine)."""
    return 0x8000 if (a4, wave) == (0, 0) else wave << 16


def records(words: dict[tuple[str, int, int], int]) -> list[bytes]:
    """The 48 voice records of one apply: four flag bytes, then four little-endian offset words.

    `words` maps `(chip, core, dm)` to the word sent.
    """
    out = []
    for chip, core in CORES:
        flags = bytes(words[chip, core, FLAGS_AT + 4 * op] & 0xFF for op in range(OPERATORS))
        for voice in range(VOICES):
            base = OFFSETS_AT + VOICE_STRIDE * voice
            offs = (words[chip, core, base + op] for op in range(OPERATORS))
            out.append(flags + b"".join(w.to_bytes(4, "little") for w in offs))
    return out


def fingerprint(chunks, seed: int = FNV_SEED) -> int:  # noqa: ANN001
    """FNV-1a 64 over the bytes of `chunks`."""
    h = seed
    for chunk in chunks:
        for b in chunk:
            h = ((h ^ b) * FNV_PRIME) & 0xFFFFFFFFFFFFFFFF
    return h


def capture(code: Path, sram: Path, cache: Path | None) -> int:  # pragma: no cover - needs firmware
    import arm_edit_capture as c
    import arm_emu as ae
    import arm_steady as ast
    import synth_p_writer as pw
    import unicorn

    emu, _blob = c.settled_emulator(code, sram, cache)
    if not any(lo <= c.SCRATCH <= hi for lo, hi, _ in emu.uc.mem_regions()):
        emu.uc.mem_map(c.SCRATCH, ae.PAGE)
    store = next(s for s in c.first_store_per_layer(c.find_stores(emu)) if s.layer == 4)
    seen: list[int] = []
    emu.uc.hook_add(
        unicorn.UC_HOOK_CODE,
        lambda uc, *_: seen.append(uc.reg_read(unicorn.arm_const.UC_ARM_REG_R0)),
        begin=pw.SENDER,
        end=pw.SENDER,
    )
    emu.write32(c.value_cell(emu, store.address, 0x127), 3 << 16)
    c.apply_value(emu, store.address, 0x127, 3 << 16, 2000)
    strip = seen[-1]
    blob = ast.snapshot(emu)

    def run(t: int, a4: int, wave: int) -> list[bytes]:
        ast.restore(emu, blob)
        emu.install_dsp_ports()
        emu.write32(strip + pw.PENDING_TYPE, t)
        emu.write32(strip + pw.PENDING_A, 0)
        emu.write32(strip + pw.PENDING_B, 0)
        emu.write32(strip + 0xA4, a4)
        emu.write32(strip + 0xA8, wave_word(a4, wave))
        emu.clear_messages()
        ast.call_preserving(emu, pw.APPLY, strip)
        return records(
            {
                (m.chip, m.core, m.dm_word): m.word2 & 0xFFFFFFFF
                for m in emu.messages
                if FLAGS_AT <= m.dm_word < END
            }
        )

    h = FNV_SEED
    for t in TYPES:
        for a4, waves in BANKS:
            for wave in range(waves):
                h = fingerprint(run(t, a4, wave), h)
        print(f"type {t} done", flush=True)
    print(f"fingerprint {h:#018x}")
    return 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("code", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path)
    args = ap.parse_args(argv)
    return capture(args.code, args.sram, args.cache)


if __name__ == "__main__":
    raise SystemExit(main())
