#!/usr/bin/env python3
"""Verify FX Core 1 bus row words (`DM(0xC2780 + 15*i)`) in `fx1-bus-words.csv` and a boot log.

Reads derived IEEE 754 float32 bit patterns from `docs/research/data/fx1-bus-words.csv` and
checks that:
- each record's left (`+1`) and right (`+2`) addresses match `ROW_BASE + ROW_STRIDE * r + k`;
- each `bits_hex` decodes bit-exactly to `value_f32` as IEEE 754 binary32;
- optionally (`--boot-log PATH`), the last write to FX core 1 in `boot_log.jsonl` matches both
  left (`+1`) and right (`+2`) words bit-exactly.

The Rust test `level_chain::tests::fx1_bus_words_match_boot_log_csv` ties the constants in
`crates/nord-core/src/level_chain.rs` to the CSV. Capture a boot log with
`tools/arm_bulk_tables.py capture ... --out target/bulk`.

Usage:
    uv run python tools/check_fx1_bus_words.py
    uv run python tools/check_fx1_bus_words.py --boot-log target/bulk/boot_log.jsonl
"""

from __future__ import annotations

import argparse
import csv
import json
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CSV_PATH = ROOT / "docs" / "research" / "data" / "fx1-bus-words.csv"

ROW_BASE = 0xC2780
ROW_STRIDE = 15

RECORD_META: dict[int, tuple[str, str]] = {
    0: ("smp_a", "pre"),
    1: ("smp_b", "pre"),
    2: ("synth_a", "pre"),
    3: ("synth_b", "pre"),
    4: ("synth_c", "pre"),
    5: ("smp_a", "post"),
    6: ("smp_b", "post"),
    7: ("synth_a", "post"),
    8: ("synth_b", "post"),
    9: ("synth_c", "post"),
}


def f32_bits(value: float) -> int:
    return struct.unpack("<I", struct.pack("<f", value))[0]


def bits_f32(bits: int) -> float:
    return struct.unpack("<f", struct.pack("<I", bits & 0xFFFFFFFF))[0]


def load_csv(path: Path = CSV_PATH) -> dict[int, dict[str, str]]:
    rows: dict[int, dict[str, str]] = {}
    with path.open(newline="", encoding="utf-8") as f:
        for row in csv.DictReader(f):
            rec = int(row["record"])
            rows[rec] = row
    return rows


def check_csv(rows: dict[int, dict[str, str]]) -> list[str]:
    errors: list[str] = []
    expected_recs = set(RECORD_META)
    if set(rows) != expected_recs:
        errors.append(f"expected records {sorted(expected_recs)}, got {sorted(rows)}")
        return errors
    for rec, (bus, role) in sorted(RECORD_META.items()):
        row = rows[rec]
        if row["bus"] != bus or row["role"] != role:
            errors.append(
                f"record {rec}: expected ({bus}, {role}), got ({row['bus']}, {row['role']})"
            )
        want_l = ROW_BASE + ROW_STRIDE * rec + 1
        want_r = ROW_BASE + ROW_STRIDE * rec + 2
        if int(row["dm_left"], 16) != want_l:
            errors.append(f"record {rec}: dm_left {row['dm_left']} != {hex(want_l)}")
        if int(row["dm_right"], 16) != want_r:
            errors.append(f"record {rec}: dm_right {row['dm_right']} != {hex(want_r)}")
        bits = int(row["bits_hex"], 16)
        val = float(row["value_f32"])
        if f32_bits(val) != bits:
            errors.append(
                f"record {rec}: value_f32 {val} encodes to {hex(f32_bits(val))}, "
                f"not {row['bits_hex']}"
            )
    return errors


def extract_boot_log_words(lines) -> dict[tuple[int, int], int]:
    """Return `{(record, word): bits}` for the last write to FX core 1 records 0..9 words 1..2."""
    found: dict[tuple[int, int], int] = {}
    for line in lines:
        if not line.strip():
            continue
        m = json.loads(line)
        if m.get("chip") != "FX" or m.get("core") != 1:
            continue
        off = int(m["dm"], 16) - ROW_BASE
        if off < 0:
            continue
        rec, word = divmod(off, ROW_STRIDE)
        if 0 <= rec < 10 and word in (1, 2):
            found[(rec, word)] = int(m["w2"], 16) & 0xFFFFFFFF
    return found


def check_boot_log(rows: dict[int, dict[str, str]], found: dict[tuple[int, int], int]) -> list[str]:
    errors: list[str] = []
    for rec in sorted(RECORD_META):
        want = int(rows[rec]["bits_hex"], 16)
        for word, label in ((1, "left"), (2, "right")):
            got = found.get((rec, word))
            if got is None:
                errors.append(f"record {rec} ({label}): missing in boot log")
            elif got != want:
                errors.append(
                    f"record {rec} ({label}): boot log {hex(got)} ({bits_f32(got)!r}) "
                    f"!= csv {hex(want)} ({bits_f32(want)!r})"
                )
    return errors


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - CLI entry point
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    ap.add_argument("--csv", type=Path, default=CSV_PATH, help="path to fx1-bus-words.csv")
    ap.add_argument("--boot-log", type=Path, help="optional boot_log.jsonl for exact cross-check")
    args = ap.parse_args(argv)

    rows = load_csv(args.csv)
    errors = check_csv(rows)
    if args.boot_log:
        with args.boot_log.open(encoding="utf-8") as f:
            found = extract_boot_log_words(f)
        errors += check_boot_log(rows, found)
    if errors:
        for e in errors:
            print(f"ERROR: {e}", file=sys.stderr)
        return 1
    mode = "CSV + boot log" if args.boot_log else "CSV"
    print(f"fx1-bus-words OK ({mode}): {len(rows)} records verified bit-exact (IEEE 754 binary32).")
    return 0


if __name__ == "__main__":
    sys.exit(main())
