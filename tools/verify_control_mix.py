#!/usr/bin/env python3
"""Verify provenance notes for `engine/control_laws.rs` and `engine/mix.rs`.

Checks reproducible evidence in `docs/research/data/` (and optionally OS v1.66
`bank0_CODE.bin`) without storing or printing firmware bytes or disassembly
(D20, D128).

Usage:
    uv run python tools/verify_control_mix.py [--code PATH] [--data-dir PATH]
"""

from __future__ import annotations

import argparse
import csv
import math
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_DATA = ROOT / "docs" / "research" / "data"

# Organ swell DM word addresses (from `docs/research/arm-control-laws.md` s2).
SWELL_TABLE = (0xB458D, 0xB454D, 0xB450D, 0xB44CD)
SWELL_FULL_WORD = 0x7FFFFF

CONTROL_LAWS_RS = ROOT / "crates" / "nord-core" / "src" / "engine" / "control_laws.rs"
PSTICK_RS = ROOT / "crates" / "nord-core" / "src" / "engine" / "pstick.rs"


def rust_values(path: Path, name: str) -> list[float]:
    """Numbers of a Rust `const NAME: type = value;` (scalar or array)."""
    m = re.search(
        rf"\bconst\s+{name}\s*:\s*(?:\[[^\]]*\]|\w+)\s*=\s*\[?([^\];]+)\]?\s*;",
        path.read_text(encoding="utf-8"),
    )
    if not m:
        raise ValueError(f"constant {name} not found in {path}")
    return [float(tok.replace("_", "")) for tok in m.group(1).split(",") if tok.strip()]


def load_rust_constants(control_laws: Path = CONTROL_LAWS_RS, pstick: Path = PSTICK_RS) -> dict:
    """The constants of `control_laws.rs` and `pstick.rs` that the checks evaluate."""
    at = [int(v) for v in rust_values(control_laws, "TAPER_KNOT_AT")]
    gain = rust_values(control_laws, "TAPER_KNOT_GAIN")
    return {
        "TAPER_KNOTS": tuple(zip(at, gain, strict=True)),
        "B3_SWELL_BLEED": rust_values(control_laws, "B3_SWELL_BLEED")[0],
        "B3_SWELL_BLEED_CORRELATION": rust_values(control_laws, "B3_SWELL_BLEED_CORRELATION")[0],
        "PSTICK_RANGE_LIST": tuple(int(v) for v in rust_values(pstick, "PSTICK_RANGE_LIST")),
    }


_RUST = load_rust_constants()
TAPER_KNOTS = _RUST["TAPER_KNOTS"]
B3_SWELL_BLEED = _RUST["B3_SWELL_BLEED"]
B3_SWELL_BLEED_CORRELATION = _RUST["B3_SWELL_BLEED_CORRELATION"]
PSTICK_RANGE_LIST = _RUST["PSTICK_RANGE_LIST"]


def swell_word(v: int) -> float:
    n = SWELL_FULL_WORD if v >= 127 else 520 * max(v, 0) * max(v, 0)
    return n / 8_388_608.0


def b3_swell_gain(w: float) -> float:
    f, c = B3_SWELL_BLEED, B3_SWELL_BLEED_CORRELATION
    a = math.sqrt((c * f) ** 2 + 1.0 - f * f) - c * f
    aw = a * min(max(w, 0.0), 1.0)
    return math.sqrt(f * f + aw * aw + 2.0 * c * f * aw)


def volume_taper(v: int) -> float:
    if v <= 0:
        return 0.0
    v = min(v, 127)
    for (a, ga), (b, gb) in zip(TAPER_KNOTS, TAPER_KNOTS[1:]):
        if v == b:
            return gb
        if v < b:
            return ga * (gb / ga) ** ((v - a) / (b - a))
    return 1.0


def synth_bend_semitones(norm: float, semitones: int) -> float:
    reach = 2.0 if (semitones < 0 and norm >= 0.0) else float(abs(semitones))
    x = abs(norm)
    mag = min(reach, 2.0) * x + max(reach - 2.0, 0.0) * x * x
    return math.copysign(mag, norm)


def check_swell_addr_table(code: bytes) -> dict[str, object]:
    """Locate the contiguous 4-word organ swell DM address table in `bank0_CODE.bin`."""
    needle = struct.pack("<4I", *SWELL_TABLE)
    offsets: list[int] = []
    start = 0
    while True:
        idx = code.find(needle, start)
        if idx < 0:
            break
        offsets.append(idx)
        start = idx + 1
    preceded_by_full = [
        off >= 4 and struct.unpack_from("<I", code, off - 4)[0] == SWELL_FULL_WORD
        for off in offsets
    ]
    return {
        "offsets": [hex(o) for o in offsets],
        "preceded_by_full_word": preceded_by_full,
        "count": len(offsets),
    }


def _db(gain: float) -> float:
    return 20.0 * math.log10(gain)


def check_volume_taper_csv(csv_path: Path) -> dict[str, object]:
    """Check `volume_taper` against `volume*` rows in `native-vs-lle-controllers.csv`."""
    errors: list[tuple[str, str, float]] = []
    with csv_path.open(newline="") as f:
        for row in csv.DictReader(f):
            if not row["case"].startswith("volume") or not row["oracle"]:
                continue
            v = int(row["case"].removeprefix("volume"))
            expected_db = _db(volume_taper(v))
            oracle_db = float(row["oracle"])
            errors.append((row["program"], row["case"], expected_db - oracle_db))
    max_abs = max((abs(e) for _, _, e in errors), default=0.0)
    return {"rows": len(errors), "max_abs_db": max_abs, "errors": errors}


def check_organ_swell_csv(csv_path: Path) -> dict[str, object]:
    """Check Vox and B3 swell laws against `swell*` rows in `native-vs-lle-controllers.csv`."""
    vox: list[tuple[str, float, float]] = []
    b3: list[tuple[str, float, float]] = []
    with csv_path.open(newline="") as f:
        for row in csv.DictReader(f):
            if not row["case"].startswith("swell") or not row["oracle"]:
                continue
            v = int(row["case"].removeprefix("swell"))
            oracle_db = float(row["oracle"])
            if "Vox" in row["program"]:
                law_db = _db(swell_word(v))
                vox.append((row["case"], law_db, law_db - oracle_db))
            elif "B3" in row["program"]:
                law_db = _db(b3_swell_gain(swell_word(v)))
                b3.append((row["case"], law_db, law_db - oracle_db))
    return {
        "vox_rows": len(vox),
        "vox_max_abs_db": max((abs(e) for _, _, e in vox), default=0.0),
        "vox": vox,
        "b3_rows": len(b3),
        "b3_max_abs_db": max((abs(e) for _, _, e in b3), default=0.0),
        "b3": b3,
    }


def check_bend_cents_vs_synth_csv(csv_path: Path) -> dict[str, object]:
    """Compare `control_laws::bend_cents` and `pstick::synth_bend_semitones` vs ARM CSV."""
    per_range: list[dict[str, object]] = []
    with csv_path.open(newline="") as f:
        rows = list(csv.DictReader(f))
    for ridx, r in enumerate(PSTICK_RANGE_LIST):
        sub = [row for row in rows if row["enable"] == "1" and int(row["range_index"]) == ridx]
        if not sub:
            continue
        max_floor_err = 0.0
        max_synth_err = 0.0
        for row in sub:
            val = int(row["value"])
            got_cents = float(row["semitones"]) * 100.0
            norm = (val - 8192) / 8192.0
            floor_cents = float(math.floor(norm * r * 100.0))
            synth_cents = synth_bend_semitones(norm, r) * 100.0
            max_floor_err = max(max_floor_err, abs(got_cents - floor_cents))
            max_synth_err = max(max_synth_err, abs(got_cents - synth_cents))
        per_range.append(
            {
                "range_index": ridx,
                "semitones": r,
                "rows": len(sub),
                "max_floor_linear_err_cents": max_floor_err,
                "max_synth_law_err_cents": max_synth_err,
            }
        )
    return {
        "ranges": len(per_range),
        "total_rows": sum(int(item["rows"]) for item in per_range),
        "per_range": per_range,
    }


def failures(
    vol: dict[str, object],
    swell: dict[str, object],
    bend: dict[str, object],
    table: dict[str, object] | None = None,
) -> list[str]:
    """The bounds the `control_laws.rs` comments rest on; one line per miss."""
    bad = []
    if table is not None and table["count"] == 0:
        bad.append("swell address table not found")
    if vol["rows"] != 18 or vol["max_abs_db"] >= 1.7:
        bad.append(f"volume taper: rows={vol['rows']} max={vol['max_abs_db']:.2f} dB")
    if swell["vox_rows"] != 3 or swell["vox_max_abs_db"] >= 0.1:
        bad.append(f"Vox swell: rows={swell['vox_rows']} max={swell['vox_max_abs_db']:.2f} dB")
    if swell["b3_rows"] != 3 or swell["b3_max_abs_db"] >= 0.6:
        bad.append(f"B3 swell: rows={swell['b3_rows']} max={swell['b3_max_abs_db']:.2f} dB")
    if bend["total_rows"] != 140 or any(
        item["max_synth_law_err_cents"] >= 0.001 for item in bend["per_range"]
    ):
        bad.append(f"synth bend: rows={bend['total_rows']} or law error >= 0.001 cents")
    return bad


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--code", type=Path, help="optional path to OS v1.66 bank0_CODE.bin")
    ap.add_argument("--data-dir", type=Path, default=DEFAULT_DATA)
    ns = ap.parse_args(argv)

    ctrl_csv = ns.data_dir / "native-vs-lle-controllers.csv"
    bend_csv = ns.data_dir / "pstick-synth-bend.csv"

    tbl = None
    if ns.code is not None:
        tbl = check_swell_addr_table(ns.code.read_bytes())
        print(
            f"swell_table: count={tbl['count']} offsets={tbl['offsets']} "
            f"preceded_by_0x7fffff={tbl['preceded_by_full_word']}"
        )

    vol = check_volume_taper_csv(ctrl_csv)
    print(f"volume_taper: rows={vol['rows']} max_abs_err={vol['max_abs_db']:.2f} dB")

    sw = check_organ_swell_csv(ctrl_csv)
    print(
        f"organ_swell: vox_rows={sw['vox_rows']} vox_max_abs={sw['vox_max_abs_db']:.2f} dB, "
        f"b3_rows={sw['b3_rows']} b3_max_abs={sw['b3_max_abs_db']:.2f} dB"
    )

    bd = check_bend_cents_vs_synth_csv(bend_csv)
    print(f"synth_bend: ranges={bd['ranges']} total_rows={bd['total_rows']}")
    for item in bd["per_range"]:
        print(
            f"  idx={item['range_index']} R={item['semitones']:3d}: "
            f"floor_linear_err={item['max_floor_linear_err_cents']:8.3f} c, "
            f"synth_law_err={item['max_synth_law_err_cents']:.4f} c"
        )
    bad = failures(vol, sw, bd, tbl)
    for line in bad:
        print(f"FAIL: {line}", file=sys.stderr)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
