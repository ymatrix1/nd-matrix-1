#!/usr/bin/env python3
"""Verify the firmware UI strings quoted in `fx/types.rs` and the wah type-9 law.

Checks (zero raw firmware bytes or disassembly stored, D20/D128):
  1. `AmpCabinet` UI strings and offsets in OS v1.66 `bank0_CODE.bin` (when present).
  2. `DelayFeedbackFx` UI strings and offsets in OS v1.66 `bank0_CODE.bin` (when present).
  3. `kFx1Type = 9` (`Edt_Effects_kFx1RateClkDiv`, `ctx = -16`) law `v / 128.0` against every
     sampled knot in `docs/research/data/fx-param-fits.csv`, and `RATE_9` offset -16 in
     `fx/fw_mod1_data.rs` holds those words.

The string checks prove what the firmware image holds, not the Rust enums in `fx/types.rs`.

Usage:
    uv run python tools/verify_fx_mod_lim_types.py [--code PATH] [--fits PATH]
"""

from __future__ import annotations

import argparse
import csv
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_CODE = ROOT / "target" / "fw_unpacked" / "bank0_CODE.bin"
DEFAULT_RUST = ROOT / "crates" / "nord-core" / "src" / "fx" / "fw_mod1_data.rs"
DEFAULT_FITS = ROOT / "docs" / "research" / "data" / "fx-param-fits.csv"

AMP_SIM_STRINGS: tuple[tuple[int, str], ...] = (
    (0x2CC6CC, "Twin Type I"),
    (0x2CC6D8, "Twin Type II"),
    (0x2CC6E8, "JC Type I"),
    (0x2CC6F4, "JC Type II"),
    (0x2CC700, "Small Speaker"),
    (0x2CC710, "Very Small Speaker"),
    (0x2CC724, "To Rotary"),
    (0x2CC730, "LP24"),
    (0x2CC738, "HP24"),
)

DELAY_FB_FX_STRINGS: tuple[tuple[int, str], ...] = (
    (0x2CC790, "Ensemble Deep"),
    (0x2CC7A0, "Vibe"),
    (0x2CC7A8, "Flam 20 ms"),
    (0x2CC7B4, "Flam 40 ms"),
    (0x2CC7C0, "Space 50 Wet"),
    (0x2CC7D0, "Space 100 Wet"),
    (0x2CC7E0, "Delay Feedback Effect"),
)


def read_c_string(data: bytes, offset: int) -> str:
    """Read a null-terminated ASCII string at `offset`."""
    end = data.find(b"\x00", offset)
    if end < 0:
        raise ValueError(f"unterminated string at {offset:#x}")
    return data[offset:end].decode("ascii")


def verify_ui_strings(data: bytes, expected: tuple[tuple[int, str], ...]) -> list[str]:
    """Return a list of mismatch descriptions (empty when all match)."""
    errors: list[str] = []
    for offset, want in expected:
        if offset >= len(data):
            errors.append(f"{offset:#x}: out of range (size {len(data)})")
            continue
        got = read_c_string(data, offset)
        if got != want:
            errors.append(f"{offset:#x}: got {got!r}, want {want!r}")
    return errors


def parse_sample_knots(samples: str) -> list[tuple[int, int]]:
    """Parse `v:0xWORD;...` pairs from `fx-param-fits.csv`."""
    knots: list[tuple[int, int]] = []
    for item in samples.split(";"):
        item = item.strip()
        if not item:
            continue
        v_str, word_str = item.split(":", 1)
        knots.append((int(v_str), int(word_str, 16)))
    return knots


def rust_rate9_words(rust_path: Path) -> list[int]:
    """The `words` of the `off: -16` law of `RATE_9` in `fw_mod1_data.rs`."""
    src = rust_path.read_text(encoding="utf-8")
    table = re.search(r"const RATE_9: &\[Law\] = &\[(.*?)\n\];", src, re.DOTALL)
    law = table and re.search(r"off: -16, float: true, words: \[([^\]]*)\]", table.group(1))
    if not law:
        raise ValueError(f"RATE_9 offset -16 not found in {rust_path}")
    return [int(w.replace("_", ""), 16) for w in law.group(1).split(",") if w.strip()]


def verify_wah9_c16_law(
    fits_path: Path, rust_path: Path = DEFAULT_RUST
) -> tuple[int, float, list[str]]:
    """Check `Fx1` type 9 `Edt_Effects_kFx1RateClkDiv` at `ctx = -16` equals `v / 128.0`,
    and that the words the Rust table ships (`RATE_9`, offset -16) are the sampled words.

    Returns `(knot_count, max_abs_err, errors)`.
    """
    errors: list[str] = []
    matched_row: dict[str, str] | None = None
    with fits_path.open(encoding="utf-8", newline="") as f:
        for row in csv.DictReader(f):
            if (
                row.get("slot") == "Fx1"
                and row.get("type") == "9"
                and row.get("id") == "Edt_Effects_kFx1RateClkDiv"
                and row.get("ctx") == "-16"
            ):
                matched_row = row
                break
    if matched_row is None:
        return 0, float("inf"), ["missing Fx1 type 9 Edt_Effects_kFx1RateClkDiv ctx=-16 row"]

    knots = parse_sample_knots(matched_row["samples"])
    if not knots:
        return 0, float("inf"), ["no sample knots found"]

    shipped = rust_rate9_words(rust_path)
    if shipped != [word for _, word in knots]:
        errors.append("RATE_9 offset -16 words differ from the sampled knots")

    max_err = 0.0
    for v, word in knots:
        got = struct.unpack("<f", struct.pack("<I", word))[0]
        want = v / 128.0
        err = abs(got - want)
        if err > max_err:
            max_err = err
        if err != 0.0:
            errors.append(f"v={v}: got {got!r} ({word:#010x}), want {want!r}, err={err:g}")
    return len(knots), max_err, errors


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--code", type=Path, default=DEFAULT_CODE)
    parser.add_argument("--fits", type=Path, default=DEFAULT_FITS)
    args = parser.parse_args(argv)

    failed = False

    n_knots, max_err, wah_errors = verify_wah9_c16_law(args.fits)
    print(f"wah9 c[-16] v/128: {n_knots} knots, max_err={max_err:g}")
    for e in wah_errors:
        print(f"  FAIL: {e}")
    failed = failed or bool(wah_errors)

    if args.code.is_file():
        data = args.code.read_bytes()
        for label, table in [
            ("AmpCabinet UI strings", AMP_SIM_STRINGS),
            ("DelayFeedbackFx UI strings", DELAY_FB_FX_STRINGS),
        ]:
            errs = verify_ui_strings(data, table)
            print(f"{label}: {len(table) - len(errs)}/{len(table)} matched")
            for e in errs:
                print(f"  FAIL: {e}")
            failed = failed or bool(errs)
    else:
        print(f"bank0_CODE.bin not found at {args.code}; skipping UI string checks")

    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
