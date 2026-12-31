#!/usr/bin/env python3
"""Verify provenance tags for `fx/mod2_spin.rs` and `synth/filter_gain.rs`.

Reads only committed repository files (zero firmware bytes or disassembly, D20/D128):
- `crates/nord-core/src/synth/filter_gain.rs` vs `docs/research/data/synth-filter-gain-oracle.csv`
- `crates/nord-core/src/fx/mod2_spin.rs` vs `docs/research/data/fx-mod2-rows.csv` and
  `docs/research/data/fx-mod2-tables.csv`

For `filter_gain.rs`, verifies each compiled-in `filter_gain_db` entry against the
mean of `gap_db` per filter type (excluding rows more than 8.0 dB from the type median).
For `mod2_spin.rs`, parses the 9 legacy fallback constants and compares them against the
firmware `ens`/`spin` instance words and modulation table, reporting divergences that
prevent promoting the legacy constants to `VERIFIED`.
"""

from __future__ import annotations

import csv
import math
import re
import statistics
import struct
import sys
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FILTER_GAIN_RS = ROOT / "crates/nord-core/src/synth/filter_gain.rs"
FILTER_GAIN_CSV = ROOT / "docs/research/data/synth-filter-gain-oracle.csv"
MOD2_SPIN_RS = ROOT / "crates/nord-core/src/fx/mod2_spin.rs"
MOD2_ROWS_CSV = ROOT / "docs/research/data/fx-mod2-rows.csv"
MOD2_TABLES_CSV = ROOT / "docs/research/data/fx-mod2-tables.csv"

OUTLIER_DB = 8.0
FIRMWARE_FRAME_RATE_HZ = 43_402.34375

FILTER_ARM_RE = re.compile(r"FilterModel::(\w+)\s*=>\s*([-+]?\d+(?:\.\d+)?)")
CONST_F32_RE = re.compile(r"const\s+(\w+):\s*f32\s*=\s*([-+]?\d+(?:\.\d+)?)\s*;")


@dataclass(frozen=True)
class FilterGainCheck:
    model: str
    n: int
    table_db: float
    mean_db: float
    err_db: float
    min_db: float
    max_db: float
    std_db: float
    excluded: tuple[str, ...]


@dataclass(frozen=True)
class Mod2SpinReport:
    constants: dict[str, float]
    ens_center_frames: float
    ens_center_ms: float
    ens_table_len: int
    ens_table_peak_frames: float
    ens_table_peak_ms: float
    ens_gain_word: float
    spin_speed_min_word: int
    spin_speed_max_word: int
    spin_lfo_poly: tuple[float, float, float]
    spin_xover_like_words: tuple[float, float, float, float]


def _word_to_f32(hex_word: str) -> float:
    return struct.unpack("<f", struct.pack("<I", int(hex_word, 16)))[0]


def parse_filter_gain_table(rs_text: str) -> dict[str, float]:
    table = {m.group(1): float(m.group(2)) for m in FILTER_ARM_RE.finditer(rs_text)}
    expected = {"Lp12", "Lp24", "Ladder24", "HighPass", "BandPass"}
    missing = expected - set(table)
    if missing:
        raise ValueError(f"missing FilterModel entries: {sorted(missing)}")
    return table


def verify_filter_gain(
    rs_text: str | None = None,
    csv_text: str | None = None,
) -> list[FilterGainCheck]:
    if rs_text is None:
        rs_text = FILTER_GAIN_RS.read_text(encoding="utf-8")
    if csv_text is None:
        csv_text = FILTER_GAIN_CSV.read_text(encoding="utf-8")

    table = parse_filter_gain_table(rs_text)
    by_model: dict[str, list[tuple[str, float]]] = {}
    reader = csv.DictReader(csv_text.splitlines())
    for row in reader:
        oracle_db = float(row["oracle_filter_gain_db"])
        native_db = float(row["native_filter_gain_db"])
        gap_db = float(row["gap_db"])
        if abs((oracle_db - native_db) - gap_db) > 0.02:
            raise ValueError(f"{row['program']}: gap_db {gap_db} != oracle - native")
        by_model.setdefault(row["filter_model"], []).append((row["program"], gap_db))

    results: list[FilterGainCheck] = []
    for model in sorted(by_model):
        items = by_model[model]
        med = statistics.median(g for _, g in items)
        keep = [(p, g) for p, g in items if abs(g - med) <= OUTLIER_DB]
        excl = tuple(p for p, g in items if abs(g - med) > OUTLIER_DB)
        vals = [g for _, g in keep]
        mean = sum(vals) / len(vals)
        var = sum((v - mean) ** 2 for v in vals) / len(vals)
        tbl = table[model]
        results.append(
            FilterGainCheck(
                model=model,
                n=len(vals),
                table_db=tbl,
                mean_db=mean,
                err_db=tbl - mean,
                min_db=min(vals),
                max_db=max(vals),
                std_db=math.sqrt(var),
                excluded=excl,
            )
        )
    return results


def parse_mod2_spin_constants(rs_text: str) -> dict[str, float]:
    consts = {m.group(1): float(m.group(2)) for m in CONST_F32_RE.finditer(rs_text)}
    expected = {
        "SPIN_RAMP_TAU_S",
        "SPIN_XOVER_HZ",
        "SPIN_AM_MAIN",
        "SPIN_AM_OTHER",
        "SPIN_DELAY_BASE_MS",
        "SPIN_DELAY_DEPTH_MS",
        "ENS_BASE_MS",
        "ENS_DEPTH_MS",
        "ENS_WET",
    }
    missing = expected - set(consts)
    if missing:
        raise ValueError(f"missing mod2_spin constants: {sorted(missing)}")
    return {k: consts[k] for k in sorted(expected)}


def inspect_mod2_spin(
    rs_text: str | None = None,
    rows_csv_text: str | None = None,
    tables_csv_text: str | None = None,
) -> Mod2SpinReport:
    if rs_text is None:
        rs_text = MOD2_SPIN_RS.read_text(encoding="utf-8")
    if rows_csv_text is None:
        rows_csv_text = MOD2_ROWS_CSV.read_text(encoding="utf-8")
    if tables_csv_text is None:
        tables_csv_text = MOD2_TABLES_CSV.read_text(encoding="utf-8")

    consts = parse_mod2_spin_constants(rs_text)

    ens_rows: dict[int, str] = {}
    spin_rows: dict[int, str] = {}
    for row in csv.DictReader(rows_csv_text.splitlines()):
        off = int(row["offset"])
        if row["name"] == "ens":
            ens_rows[off] = row["word"]
        elif row["name"] == "spin":
            spin_rows[off] = row["word"]

    ens_vals = [
        _word_to_f32(row["word"])
        for row in csv.DictReader(tables_csv_text.splitlines())
        if row["table"] == "ens"
    ]
    if not ens_vals:
        raise ValueError("missing ens table entries in fx-mod2-tables.csv")

    ens_center_frames = abs(_word_to_f32(ens_rows[6]))
    ens_peak_frames = max(abs(v) for v in ens_vals)
    fs_khz = FIRMWARE_FRAME_RATE_HZ / 1000.0

    return Mod2SpinReport(
        constants=consts,
        ens_center_frames=ens_center_frames,
        ens_center_ms=ens_center_frames / fs_khz,
        ens_table_len=len(ens_vals),
        ens_table_peak_frames=ens_peak_frames,
        ens_table_peak_ms=ens_peak_frames / fs_khz,
        ens_gain_word=_word_to_f32(ens_rows[2]),
        spin_speed_min_word=int(spin_rows[-17], 16),
        spin_speed_max_word=int(spin_rows[-16], 16),
        spin_lfo_poly=(
            _word_to_f32(spin_rows[23]),
            _word_to_f32(spin_rows[24]),
            _word_to_f32(spin_rows[25]),
        ),
        spin_xover_like_words=(
            _word_to_f32(spin_rows[15]),
            _word_to_f32(spin_rows[16]),
            _word_to_f32(spin_rows[17]),
            _word_to_f32(spin_rows[18]),
        ),
    )


def main() -> int:
    fg = verify_filter_gain()
    print("=== synth/filter_gain.rs vs docs/research/data/synth-filter-gain-oracle.csv ===")
    failed = False
    for c in fg:
        tol = 0.025 if c.model == "BandPass" else 0.005
        ok = abs(c.err_db) <= tol
        if not ok:
            failed = True
        excl = f" excl={list(c.excluded)}" if c.excluded else ""
        print(
            f"  {c.model:8s} n={c.n} table={c.table_db:+.2f} mean={c.mean_db:+.4f} "
            f"err={c.err_db:+.4f} dB std={c.std_db:.2f} range=[{c.min_db:+.2f}, {c.max_db:+.2f}]"
            f"{excl} {'OK' if ok else 'FAIL'}"
        )

    m = inspect_mod2_spin()
    print("=== fx/mod2_spin.rs (legacy model) vs firmware ens/spin data ===")
    print(
        f"  ENS_BASE_MS:  legacy={m.constants['ENS_BASE_MS']:.3f} ms, "
        f"fw c[6..10]={m.ens_center_frames:.1f} frames ({m.ens_center_ms:.3f} ms @ 43.4 kHz), "
        f"diff={m.constants['ENS_BASE_MS'] - m.ens_center_ms:+.3f} ms"
    )
    print(
        f"  ENS_DEPTH_MS: legacy={m.constants['ENS_DEPTH_MS']:.3f} ms, "
        f"fw table ({m.ens_table_len} pts) peak={m.ens_table_peak_frames:.1f} frames "
        f"({m.ens_table_peak_ms:.3f} ms @ 43.4 kHz), "
        f"diff={m.constants['ENS_DEPTH_MS'] - m.ens_table_peak_ms:+.3f} ms"
    )
    print(
        f"  ENS_WET:      legacy={m.constants['ENS_WET']:.3f}, "
        f"fw c[-2,-1,2,3]={m.ens_gain_word:.3f}"
    )
    print(
        f"  SPIN speed:   legacy exponential tau={m.constants['SPIN_RAMP_TAU_S']:.2f} s; "
        f"fw uses linear clamped integer step with bounds "
        f"0x{m.spin_speed_min_word:04x}/0x{m.spin_speed_max_word:04x}"
    )
    print(
        f"  SPIN filter:  legacy 1-pole LP {m.constants['SPIN_XOVER_HZ']:.1f} Hz; "
        f"fw filter words={[round(x, 5) for x in m.spin_xover_like_words]}"
    )
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
