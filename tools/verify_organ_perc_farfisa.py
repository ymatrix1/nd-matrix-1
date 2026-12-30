#!/usr/bin/env python3
"""Verify `b3_perc_weights.rs` and `farfisa_proc_gain.rs` claims against data and OS image.

Checks (zero firmware bytes stored; D20/D128):
- `docs/research/data/organ-percussion-keys-compact.csv` (88 rows, 2nd harmonic) and
  `organ-percussion-keys-3rd.csv` (88 rows, 3rd harmonic) against `ring_word(key, third)`.
- `crates/nord-core/src/organ/farfisa_proc_gain.rs` (`SUM0_DB`, `SUM1_DB`) against
  `docs/research/data/farfisa-proc-gain.csv` (row count, monotonic Hz, exact values, bin spread).
- Optional `--bank0 <bank0_CODE.bin>`: verifies `TABLE_FNV`, zero upper bytes of the 256 `u32`
  table entries, the keys `21..=108` weight FNV, and `CAPTURE_FNV`.

Usage:
    uv run python tools/verify_organ_perc_farfisa.py
    uv run python tools/verify_organ_perc_farfisa.py --bank0 target/fw_unpacked/bank0_CODE.bin
"""

from __future__ import annotations

import argparse
import csv
import re
import statistics
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

# Constants mirrored from crates/nord-core/src/organ/b3_perc_weights.rs.
PERC_KEYS = 128
PERC_HARMONICS = 2
PERC_BYTES = PERC_KEYS * PERC_HARMONICS * 4
PERC_UNIT = 127.0 / 524_288.0
PERC_OFFSETS = (0x27_BC7C, 0x27_BFE4)
PERC_TABLE_FNV = 0x238E_51D0_1963_B74F
PERC_WEIGHTS_FNV = 0xB9ED_5361_D4CC_A02C
PERC_CAPTURE_FNV = 0x8487_FAB6_9D89_D0DD
PERC_WINDOW_BASE = 0x95241
PERC_WINDOW_LEN = 79  # 0..=78

PAIR_RE = re.compile(r"\(\s*([0-9]+(?:\.[0-9]+)?)\s*,\s*(-?[0-9]+(?:\.[0-9]+)?)\s*\)")


def fnv1a64(data: bytes | bytearray) -> int:
    """Return 64-bit FNV-1a digest."""
    h = 0xCBF2_9CE4_8422_2325
    for b in data:
        h = ((h ^ b) * 0x0100_0000_01B3) & 0xFFFF_FFFF_FFFF_FFFF
    return h


def ring_word(key: int, third: bool, top_fold: bool = True) -> int | None:
    """Window index `0..=78` for `key` and harmonic (`third=True` for 3rd harmonic)."""
    k = key - 24 + (7 if third else 0)
    if top_fold:
        while k < 0:
            k += 12
        while k > PERC_WINDOW_LEN - 1:
            k -= 12
    return k if 0 <= k < PERC_WINDOW_LEN else None


def check_perc_csvs(root: Path = ROOT) -> tuple[int, int]:
    """Return `(checked_rows, mismatches)` for both percussion key-word CSVs."""
    specs = (
        ("docs/research/data/organ-percussion-keys-compact.csv", False),
        ("docs/research/data/organ-percussion-keys-3rd.csv", True),
    )
    checked = 0
    mismatches = 0
    for rel, third in specs:
        path = root / rel
        with path.open(encoding="utf-8", newline="") as f:
            for row in csv.DictReader(f):
                key = int(row["note"])
                got = int(row["key_weight_word"], 16) - PERC_WINDOW_BASE
                exp = ring_word(key, third, top_fold=True)
                checked += 1
                if got != exp:
                    mismatches += 1
    return checked, mismatches


def check_perc_bank0(code: bytes) -> dict[str, object]:
    """Verify the B3 percussion table hashes in an unpacked `bank0_CODE.bin`."""
    found_offset: int | None = None
    block = b""
    for off in PERC_OFFSETS:
        cand = code[off : off + PERC_BYTES]
        if len(cand) == PERC_BYTES and fnv1a64(cand) == PERC_TABLE_FNV:
            found_offset = off
            block = cand
            break
    if found_offset is None:
        return {"found_offset": None, "ok": False}

    nonzero_upper = sum(
        1 for i in range(0, PERC_BYTES, 4) if block[i + 1 : i + 4] != b"\x00\x00\x00"
    )
    vals = block[::4]

    wbytes = bytearray()
    for third in (False, True):
        for key in range(21, 109):
            idx = key * PERC_HARMONICS + int(third)
            wbytes.extend(struct.pack("<f", vals[idx] * PERC_UNIT))
    weights_fnv = fnv1a64(wbytes)

    cbytes = bytearray()
    for third in (False, True):
        written = range(21, 96) if third else range(24, 103)
        for key in range(21, 109):
            frm = key if third else max(24, min(102, key))
            v = vals[frm * PERC_HARMONICS + int(third)]
            w = (vals[key * PERC_HARMONICS + int(third)] * PERC_UNIT) if key in written else 0.0
            cbytes.extend(struct.pack("<ff", w, 2.0 * v * PERC_UNIT))
    capture_fnv = fnv1a64(cbytes)

    ok = nonzero_upper == 0 and weights_fnv == PERC_WEIGHTS_FNV and capture_fnv == PERC_CAPTURE_FNV
    return {
        "found_offset": found_offset,
        "nonzero_upper": nonzero_upper,
        "weights_fnv": weights_fnv,
        "capture_fnv": capture_fnv,
        "ok": ok,
    }


def parse_rust_pairs(src: str, const_name: str) -> list[tuple[float, float]]:
    """Extract `(hz, db)` tuples from a Rust const array literal."""
    m = re.search(rf"const\s+{re.escape(const_name)}\b[^=]*=\s*\[(.*?)\];", src, re.DOTALL)
    if not m:
        raise ValueError(f"const {const_name} not found")
    return [(float(a), float(b)) for a, b in PAIR_RE.findall(m.group(1))]


def check_farfisa_tables(root: Path = ROOT) -> dict[int, dict[str, float | int | bool]]:
    """Compare `SUM0_DB`/`SUM1_DB` in `farfisa_proc_gain.rs` with `farfisa-proc-gain.csv`."""
    rs_src = (root / "crates/nord-core/src/organ/farfisa_proc_gain.rs").read_text(encoding="utf-8")
    csv_path = root / "docs/research/data/farfisa-proc-gain.csv"
    with csv_path.open(encoding="utf-8", newline="") as f:
        rows = list(csv.DictReader(f))

    out: dict[int, dict[str, float | int | bool]] = {}
    for s in (0, 1):
        rs_pts = parse_rust_pairs(rs_src, f"SUM{s}_DB")
        csv_rows = [r for r in rows if int(r["sum"]) == s]
        csv_pts = [(float(r["hz"]), float(r["gain_db"])) for r in csv_rows]
        spreads = [float(r["spread_db"]) for r in csv_rows]
        count_ok = len(rs_pts) == len(csv_pts)
        mono_ok = all(rs_pts[i][0] < rs_pts[i + 1][0] for i in range(len(rs_pts) - 1))
        if count_ok:
            max_hz_err = max(abs(a[0] - b[0]) for a, b in zip(rs_pts, csv_pts, strict=True))
            max_db_err = max(abs(a[1] - b[1]) for a, b in zip(rs_pts, csv_pts, strict=True))
        else:
            max_hz_err = float("inf")
            max_db_err = float("inf")
        out[s] = {
            "count": len(rs_pts),
            "count_ok": count_ok,
            "mono_ok": mono_ok,
            "max_hz_err": max_hz_err,
            "max_db_err": max_db_err,
            "hz_min": min(p[0] for p in csv_pts),
            "hz_max": max(p[0] for p in csv_pts),
            "median_spread_db": statistics.median(spreads),
            "max_spread_db": max(spreads),
            "ok": count_ok and mono_ok and max_hz_err == 0.0 and max_db_err == 0.0,
        }
    return out


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--bank0", type=Path, help="optional path to unpacked bank0_CODE.bin")
    ns = ap.parse_args(argv)

    ok = True
    checked, mismatches = check_perc_csvs(ROOT)
    print(f"b3_perc_weights CSVs: {checked} rows checked, {mismatches} mismatches")
    ok = ok and mismatches == 0

    if ns.bank0:
        res = check_perc_bank0(ns.bank0.read_bytes())
        print(f"b3_perc_weights bank0: {res}")
        ok = ok and bool(res["ok"])

    farf = check_farfisa_tables(ROOT)
    for s, info in farf.items():
        print(
            f"farfisa_proc_gain sum {s}: n={info['count']} "
            f"hz=[{info['hz_min']:.2f}, {info['hz_max']:.2f}] "
            f"max_hz_err={info['max_hz_err']:.4f} max_db_err={info['max_db_err']:.4f} "
            f"median_spread={info['median_spread_db']:.2f} dB "
            f"max_spread={info['max_spread_db']:.2f} dB ok={info['ok']}"
        )
        ok = ok and bool(info["ok"])

    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
