#!/usr/bin/env python3
"""The ARM law of the Synth oscillator tune ids (OS v1.66): common word 0 from coarse and fine.

`kOscTuneCoarse` (0x12A, -24..24) and `kOscTuneFine` (0x129, -50..50) both write common block 0
word 0 (`DM(0xE02E8)` for layer A, `docs/research/synth-knob-laws.md`). The knob capture drove one
id at a time, so it could not tell whether the two values add. This tool sets both value cells and
dispatches the ids in both orders. Each id sends the sum of the values applied so far,
`(coarse + fine / 100) x 2^24` (Q8.24 semitones): the first id its own term alone, the second the
sum, which is what the engine plays as `fine + 100 coarse` cents. Every word is checked.

    uv run --with unicorn --with capstone python tools/synth_tune_law.py \\
        target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin \\
        --cache target/settled.snap

Exit code 1 if any word differs by more than `TOLERANCE` steps of `2^-24` semitone.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))

COARSE_ID, FINE_ID = 0x12A, 0x129
COARSE_RANGE, FINE_RANGE = (-24, 24), (-50, 50)
COMMON_WORD0 = 0xE02E8  # layer A common block, word 0
SEMITONE = 1 << 24
# The firmware converts `fine / 100` in fixed point / float32: allow its rounding (1 LSB of float32
# at 74 semitones is 64 steps = 0.0004 cent).
TOLERANCE = 64


def expected_word(coarse: int, fine: int) -> int:
    """Q8.24 semitones of `coarse` semitones plus `fine` cents, as a 32-bit word."""
    return round((coarse + fine / 100) * SEMITONE) & 0xFFFFFFFF


def signed(word: int) -> int:
    return word - (1 << 32) if word & 0x80000000 else word


def cases() -> list[tuple[int, int]]:
    """Every coarse step with a few fines, and every fine step with a few coarses."""
    out = {(c, f) for c in range(COARSE_RANGE[0], COARSE_RANGE[1] + 1) for f in (-50, 0, 7, 50)}
    out |= {(c, f) for f in range(FINE_RANGE[0], FINE_RANGE[1] + 1) for c in (-12, 0, 12)}
    return sorted(out)


def run(code: Path, sram: Path, cache: Path | None) -> tuple[int, int, int]:  # pragma: no cover
    """`(words checked, mismatches, worst error in steps)` over `cases`, both id orders."""
    import arm_edit_capture as cap

    emu, snapshot = cap.settled_emulator(code, sram, cache)
    if not any(b <= cap.SCRATCH <= e for b, e, _ in emu.uc.mem_regions()):
        emu.uc.mem_map(cap.SCRATCH, cap.ae.PAGE)
    store = next(
        s for s in cap.first_store_per_layer(cap.find_stores(emu)) if s.kind == "synth"
    ).address
    cells = {i: cap.value_cell(emu, store, i) for i in (COARSE_ID, FINE_ID)}
    checked = bad = worst = 0
    for coarse, fine in cases():
        values = {COARSE_ID: coarse, FINE_ID: fine}
        # both orders, and every dispatch is checked: a right second write must not hide a
        # wrong first one
        for order in ((COARSE_ID, FINE_ID), (FINE_ID, COARSE_ID)):
            cap.ast.restore(emu, snapshot)
            emu.install_dsp_ports()
            for i, v in values.items():
                emu.write32(cells[i], (v << 16) & 0xFFFFFFFF)
            applied = {COARSE_ID: 0, FINE_ID: 0}
            for i in order:
                applied[i] = values[i]
                want = signed(expected_word(applied[COARSE_ID], applied[FINE_ID]))
                during, later, err = cap.apply_value(
                    emu, store, i, (values[i] << 16) & 0xFFFFFFFF, window=20_000
                )
                if err:
                    raise RuntimeError(f"coarse {coarse} fine {fine}: {err}")
                words = [m.word2 for m in during + later if m.dm_word == COMMON_WORD0]
                if not words:
                    raise RuntimeError(f"coarse {coarse} fine {fine}: no word 0 message")
                for word in words:
                    err_steps = abs(signed(word) - want)
                    checked += 1
                    worst = max(worst, err_steps)
                    if err_steps > TOLERANCE:
                        bad += 1
                        print(f"coarse {coarse:+d} fine {fine:+d} id {i:#x}: {word:#010x}")
    return checked, bad, worst


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs local firmware
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("code", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path)
    ns = ap.parse_args(argv)
    checked, bad, worst = run(ns.code, ns.sram, ns.cache)
    print(
        f"{len(cases())} coarse/fine pairs, {checked} words, {bad} mismatches, "
        f"worst {worst} steps of 2^-24 semitone"
    )
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
