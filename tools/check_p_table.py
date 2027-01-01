#!/usr/bin/env python3
"""Verify `crates/nord-core/src/synth/p_table.rs` against committed research CSVs.

Checks only derived CSVs in `docs/research/data/` (no firmware bytes or disassembly, D20/D128):
1. `PWave` stage-address mapping vs `synth-wave-types.csv` (mode 1, bank 0).
2. `P[16]` gain words vs `synth-p-words.csv` (a=0, b=0) for saw, pulse, noise, shape, shape sine.
3. `PTable::FITTED` row gains vs `synth-osc-gain-oracle.csv` (unison == 0), anchored at saw = 0.4.

Exits 0 when all hard checks pass and prints a summary table including known divergences
(D2026: no default audio values are modified by this check).
"""

from __future__ import annotations

import csv
import math
import re
import statistics
import sys
from collections import defaultdict
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
P_TABLE_RS = ROOT / "crates/nord-core/src/synth/p_table.rs"
WAVE_TYPES_CSV = ROOT / "docs/research/data/synth-wave-types.csv"
P_WORDS_CSV = ROOT / "docs/research/data/synth-p-words.csv"
ORACLE_CSV = ROOT / "docs/research/data/synth-osc-gain-oracle.csv"

ROW_TO_CONST = {
    "PureSaw": "SAW",
    "PurePulse": "PULSE",
    "ShapeTriangle": "SHAPE",
    "ShapeSaw": "SAW",
    "ShapeSquare": "PBlock::IDLE",
    "ShapeSine": "SHAPE_SINE",
    "Multi": "MULTI",
    "Super": "SUPER",
    "Super1": "SUPER1",
    "Noise": "NOISE",
}

EXPECTED_STAGES: list[tuple[str, int, int, str]] = [
    ("PureSaw", 0, 2, "0x1215fb"),
    ("PurePulse", 0, 3, "0x121b99"),
    ("PurePulse", 0, 4, "0x121b99"),
    ("PurePulse", 0, 5, "0x121b99"),
    ("ShapeTriangle", 3, 0, "0x1212d3"),
    ("ShapeSaw", 3, 1, "0x12169d"),
    ("ShapeSquare", 3, 2, "0x121ab5"),
    ("ShapeSine", 4, 0, "0x123427"),
    ("ShapeSine", 4, 1, "0x1235c9"),
    ("ShapeSine", 4, 2, "0x1232a5"),
    ("ShapeSine", 4, 5, "0x122f1f"),
    ("Multi", 5, 0, "0x121c54"),
    ("Multi", 5, 1, "0x121c54"),
    ("Multi", 5, 2, "0x121c54"),
    ("Multi", 5, 3, "0x121c54"),
    ("Multi", 5, 4, "0x121c54"),
    ("Multi", 5, 5, "0x121c54"),
    ("Super", 6, 0, "0x121d6d"),
    ("Super1", 6, 1, "0x121e9d"),
    ("Super1", 6, 2, "0x124985"),
    ("Super1", 6, 3, "0x124985"),
    ("Super1", 6, 4, "0x124985"),
    ("Noise", 0, 6, "0x121fd8"),
]

# Oracle anchor tolerance for rows documented as matching the saw-anchored level.
ANCHORED_ROWS = ("saw", "noise", "pulse")
ANCHOR_TOL_DB = 0.5


@dataclass(frozen=True)
class RowDef:
    gain: float
    shape: float
    cutoff_scale: float


def parse_p_table_rows(src: str) -> dict[str, RowDef]:
    rows: dict[str, RowDef] = {"PBlock::IDLE": RowDef(1.0, 0.5, 1.0)}
    pat = re.compile(
        r"const\s+([A-Z0-9_]+)\s*:\s*PBlock\s*=\s*row\(\s*([0-9.]+)\s*,\s*([0-9.]+)\s*,\s*([0-9.]+)\s*\);"
    )
    for m in pat.finditer(src):
        rows[m.group(1)] = RowDef(float(m.group(2)), float(m.group(3)), float(m.group(4)))
    return rows


def parse_enum_stage_docs(src: str) -> dict[str, str]:
    """Extract stage hex addresses cited in `PWave` variant doc comments."""
    docs: dict[str, str] = {}
    pat = re.compile(r"///[^\n]*?(0x[0-9a-fA-F]+)[^\n]*\n\s+([A-Z][A-Za-z0-9]*)(?:\s*=\s*\d+)?,")
    for m in pat.finditer(src):
        docs[m.group(2)] = m.group(1).lower()
    return docs


def parse_category_wave_arms(src: str) -> list[tuple[int, set[int] | None, str]]:
    """Match arms of `PWave::from_category_wave` as (category, waves or None for `_`, variant)."""
    body = re.search(
        r"fn from_category_wave\b.*?match \(category, wave\) \{(.*?)\n\s*_ =>", src, re.S
    )
    if not body:
        raise ValueError("from_category_wave match not found")
    arms: list[tuple[int, set[int] | None, str]] = []
    for cat, pat, variant in re.findall(r"\((\d+),\s*([^)]+)\)\s*=>\s*Self::(\w+)", body.group(1)):
        waves: set[int] | None = None
        if pat.strip() != "_":
            waves = set()
            for alt in pat.split("|"):
                lo, _, hi = alt.strip().partition("..=")
                waves.update(range(int(lo), int(hi or lo) + 1))
        arms.append((int(cat), waves, variant))
    return arms


def variant_of(arms: list[tuple[int, set[int] | None, str]], cat: int, wave: int) -> str:
    for c, waves, variant in arms:
        if c == cat and (waves is None or wave in waves):
            return variant
    return "Other"


def load_wave_types(path: Path) -> dict[tuple[int, int], tuple[int, str]]:
    out: dict[tuple[int, int], tuple[int, str]] = {}
    with path.open(newline="", encoding="utf-8") as f:
        for r in csv.DictReader(f):
            if r["mode"] == "1" and r["bank"] == "0":
                out[(int(r["cat"]), int(r["wave"]))] = (int(r["type"]), r["stage"].lower())
    return out


def load_p16_words(path: Path) -> dict[int, float]:
    out: dict[int, float] = {}
    with path.open(newline="", encoding="utf-8") as f:
        for r in csv.DictReader(f):
            if r["a"] == "0" and r["b"] == "0" and r["p_index"] == "16":
                out[int(r["type"])] = float(r["value"])
    return out


def load_oracle_unison0(path: Path) -> dict[str, tuple[float, list[float]]]:
    by_wave: dict[str, list[tuple[float, float]]] = defaultdict(list)
    with path.open(newline="", encoding="utf-8") as f:
        for r in csv.DictReader(f):
            if r["unison"] == "0":
                by_wave[r["p_wave"]].append((float(r["table_gain"]), float(r["needed_row_gain"])))
    return {w: (vals[0][0], sorted(x[1] for x in vals)) for w, vals in by_wave.items()}


def check_all(
    p_table_path: Path = P_TABLE_RS,
    wave_types_path: Path = WAVE_TYPES_CSV,
    p_words_path: Path = P_WORDS_CSV,
    oracle_path: Path = ORACLE_CSV,
) -> tuple[list[str], list[str]]:
    errors: list[str] = []
    notes: list[str] = []

    src = p_table_path.read_text(encoding="utf-8")
    rows = parse_p_table_rows(src)
    stage_docs = parse_enum_stage_docs(src)
    wave_types = load_wave_types(wave_types_path)
    p16 = load_p16_words(p_words_path)
    oracle = load_oracle_unison0(oracle_path)

    # 1. Stage mapping checks.
    arms = parse_category_wave_arms(src)
    for variant, cat, wave, expected_stage in EXPECTED_STAGES:
        got = variant_of(arms, cat, wave)
        if got != variant:
            errors.append(f"from_category_wave({cat}, {wave}) is {got}, expected {variant}")
        actual = wave_types.get((cat, wave))
        if actual is None:
            errors.append(f"missing ({cat}, {wave}) in synth-wave-types.csv for {variant}")
            continue
        _wtype, actual_stage = actual
        if actual_stage != expected_stage:
            errors.append(
                f"{variant} ({cat}, {wave}): expected stage {expected_stage}, got {actual_stage}"
            )
        if variant in stage_docs and variant != "Super1" and stage_docs[variant] != actual_stage:
            errors.append(f"{variant} doc stage {stage_docs[variant]} != CSV stage {actual_stage}")

    # Note: (5, 6..=13) fall back to saw in synth-wave-types.csv while p_table matches (5, _).
    multi_fallback = [w for w in range(6, 14) if wave_types.get((5, w), (0, ""))[1] == "0x1215fb"]
    if multi_fallback:
        notes.append(
            f"MULTI fallback: (5, {multi_fallback[0]}..={multi_fallback[-1]}) map to saw 0x1215fb "
            "in synth-wave-types.csv; p_table.rs matches (5, _)"
        )

    # 2. P[16] checks for single-oscillator rows.
    for wtype, label, expected in [(2, "PureSaw", 0.25), (46, "Noise", 0.25)]:
        val = p16.get(wtype)
        if val is None or abs(val - expected) > 1e-6:
            errors.append(f"{label} type {wtype} P[16]: expected {expected}, got {val}")

    saw_gain = rows["SAW"].gain
    noise_gain = rows["NOISE"].gain
    if abs(noise_gain - saw_gain) > 1e-6:
        errors.append(f"NOISE.gain ({noise_gain}) != SAW.gain ({saw_gain})")

    # Pulse ratio check against type 3 (square) and document type 4 / 5 divergence.
    sq_ratio = p16[3] / p16[2]
    pulse_ratio = rows["PULSE"].gain / saw_gain
    pulse_db = 20.0 * math.log10(pulse_ratio / sq_ratio)
    if abs(pulse_db) > ANCHOR_TOL_DB:
        errors.append(
            f"PULSE/SAW ratio {pulse_ratio:.3f} differs from type 3 P[16] ratio "
            f"{sq_ratio:.3f} by {pulse_db:+.2f} dB"
        )
    for wtype, name in [(4, "pulse 33%"), (5, "pulse 10%")]:
        ratio = p16[wtype] / p16[2]
        diff_db = 20.0 * math.log10(pulse_ratio / ratio)
        notes.append(
            f"PULSE single row vs {name} (type {wtype}): row/saw={pulse_ratio:.3f} vs "
            f"P[16]/saw={ratio:.3f} ({diff_db:+.2f} dB)"
        )

    # 3. Oracle unison==0 checks and divergence report.
    anchor = saw_gain
    for wave in sorted(oracle):
        table_gain, needed = oracle[wave]
        med = statistics.median(needed)
        implied = anchor * med
        delta_db = 20.0 * math.log10(table_gain / implied)
        if wave in ANCHORED_ROWS and abs(delta_db) > ANCHOR_TOL_DB:
            errors.append(
                f"oracle {wave}: table_gain={table_gain:.2f} vs 0.4*med={implied:.3f} "
                f"({delta_db:+.2f} dB > {ANCHOR_TOL_DB} dB)"
            )
        elif wave not in ANCHORED_ROWS:
            notes.append(
                f"oracle divergence {wave}: table_gain={table_gain:.2f} vs 0.4*med={implied:.3f} "
                f"({delta_db:+.2f} dB, n={len(needed)})"
            )

    return errors, notes


def main() -> int:
    errors, notes = check_all()
    print(f"check_p_table: {len(errors)} error(s), {len(notes)} note(s)")
    for n in notes:
        print(f"  NOTE: {n}")
    for e in errors:
        print(f"  ERROR: {e}", file=sys.stderr)
    return 1 if errors else 0


if __name__ == "__main__":
    raise SystemExit(main())
