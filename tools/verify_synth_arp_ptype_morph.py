#!/usr/bin/env python3
"""Verify `synth/arp_pool.rs`, `synth/p_type.rs`, and `synth_morph_fields.rs` against repo data.

Parses constants and formulas directly from the Rust source files (no duplicated literals) and
embeds zero firmware bytes or disassembly (D20/D128).

Checks:
- `arp_pool.rs`:
  - `SPAN_KNOTS` is monotonic, flat at both ends, and sits inside every bracket derived from
    `docs/research/data/arp-fw-range.json` (30 rows, 14 raw values).
  - `range_steps` formula constants match all 128 rows of `docs/research/data/arp-range-span.csv`.
- `p_type.rs`:
  - Parses `type_cutoff_scale` match arms and `SUPER_LP24_TYPE_SCALE` (reported as EMPIRICAL; no
    firmware promotion claimed, D116/D221).
- `synth_morph_fields.rs`:
  - Slot 1 (`resonance = norm`): verifies `128 * knob / 127` against
    `docs/research/data/synth-res-position.csv` (6 rows), `stored == recalled` against
    `docs/research/data/synth-res-recall.csv` (111 rows), and edit-store morph additivity of
    `Edt_Syn_kFltRes` against `docs/research/data/morph-fw-law.csv` (165 rows across 3 stores).
  - Slot 5 (`osc_env_amount = norm * 2.0 - 1.0`): verifies `law == dispatch` (27 rows) and
    `law == dsp_steps` on wheel-only rows (14 rows) in `docs/research/data/morph-fw-osc-env.csv`
    (13 `at:127` rows diverge in `dsp_steps` and are reported).
  - Slot 6 (`arp_range_morphed`): verifies `.round()` (half up for non-negative values) on the
    `morph-census.md` s6 cases (`7.0, 7.25 -> 7`, `7.5, 7.75 -> 8`) and checks
    `docs/research/data/morph-fw-arp-range.csv` contains `Edt_Syn_kArpRange` entries.

Usage:
    uv run python tools/verify_synth_arp_ptype_morph.py
"""

from __future__ import annotations

import argparse
import csv
import json
import math
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ARP_POOL_RS = ROOT / "crates" / "nord-core" / "src" / "synth" / "arp_pool.rs"
P_TYPE_RS = ROOT / "crates" / "nord-core" / "src" / "synth" / "p_type.rs"
MORPH_FIELDS_RS = ROOT / "crates" / "nord-core" / "src" / "synth_morph_fields.rs"

ARP_RANGE_JSON = ROOT / "docs" / "research" / "data" / "arp-fw-range.json"
ARP_RANGE_SPAN_CSV = ROOT / "docs" / "research" / "data" / "arp-range-span.csv"
RES_POSITION_CSV = ROOT / "docs" / "research" / "data" / "synth-res-position.csv"
RES_RECALL_CSV = ROOT / "docs" / "research" / "data" / "synth-res-recall.csv"
MORPH_LAW_CSV = ROOT / "docs" / "research" / "data" / "morph-fw-law.csv"
MORPH_OSC_ENV_CSV = ROOT / "docs" / "research" / "data" / "morph-fw-osc-env.csv"
MORPH_ARP_RANGE_CSV = ROOT / "docs" / "research" / "data" / "morph-fw-arp-range.csv"

#: Known `Edt_Syn_kFltRes` store scenarios in `morph-fw-law.csv`: (base, dW, dA, dP).
RES_MORPH_STORES: dict[str, tuple[float, float, float, float]] = {
    "0x91097560": (0.0, 10.0, 20.0, -30.0),
    "0x910bf020": (0.0, 50.0, 100.0, -100.0),
    "0x910e6ae0": (24.0, 5.0, -15.0, 25.0),
}


def parse_span_knots(path: Path = ARP_POOL_RS) -> list[tuple[float, float]]:
    """Parse `SPAN_KNOTS` `(raw, span)` pairs directly from `arp_pool.rs`."""
    src = path.read_text(encoding="utf-8")
    m = re.search(r"const SPAN_KNOTS:\s*\[\(f32,\s*f32\);\s*\d+\]\s*=\s*\[(.*?)\];", src, re.S)
    if not m:
        raise ValueError(f"SPAN_KNOTS not found in {path}")
    pairs = [
        (float(a), float(b))
        for a, b in re.findall(r"\(\s*([\d.]+)\s*,\s*([\d.]+)\s*\)", m.group(1))
    ]
    if len(pairs) < 2:
        raise ValueError(f"expected >= 2 SPAN_KNOTS pairs in {path}, got {len(pairs)}")
    return pairs


def eval_span(knots: list[tuple[float, float]], raw: float) -> float:
    """Evaluate piecewise-linear `firmware_span(raw)` using parsed `SPAN_KNOTS`."""
    r = max(0.0, min(127.0, raw))
    for (r0, s0), (r1, s1) in zip(knots, knots[1:], strict=False):
        if r <= r1:
            return s0 + (s1 - s0) * (r - r0) / (r1 - r0)
    return knots[-1][1]


def parse_range_steps_params(path: Path = ARP_POOL_RS) -> tuple[int, int, int]:
    """Parse `(divisor, max_k, per_octave)` from `range_steps` in `arp_pool.rs`."""
    src = path.read_text(encoding="utf-8")
    m = re.search(
        r"fn range_steps\(raw:\s*f32\)\s*->\s*\(u16,\s*usize\)\s*\{\s*"
        r"let k\s*=\s*\(raw\.clamp\(0\.0,\s*127\.0\)\.round\(\)"
        r"\s*as\s*u16\s*/\s*(\d+)\)\.min\((\d+)\);\s*"
        r"\(k\s*/\s*(\d+)\s*\+\s*1,\s*usize::from\(k\s*%\s*(\d+)\)\)\s*\}",
        src,
        re.S,
    )
    if not m:
        raise ValueError(f"range_steps formula not found in {path}")
    div, max_k, per_oct_a, per_oct_b = (int(g) for g in m.groups())
    if per_oct_a != per_oct_b:
        raise ValueError(
            f"mismatched per-octave divisor/modulo in {path}: {per_oct_a} vs {per_oct_b}"
        )
    return div, max_k, per_oct_a


def parse_p_type_factors(path: Path = P_TYPE_RS) -> tuple[dict[str, float], float]:
    """Parse `type_cutoff_scale` match arms and `SUPER_LP24_TYPE_SCALE` from `p_type.rs`."""
    src = path.read_text(encoding="utf-8")
    m_fn = re.search(
        r"pub fn type_cutoff_scale\(model:\s*FilterModel\)\s*->\s*f32\s*\{(.*?)\n\}", src, re.S
    )
    if not m_fn:
        raise ValueError(f"type_cutoff_scale not found in {path}")
    factors: dict[str, float] = {}
    for models, val in re.findall(
        r"((?:FilterModel::\w+\s*\|\s*)*FilterModel::\w+)\s*=>\s*([\d.]+)", m_fn.group(1)
    ):
        fval = float(val)
        for name in re.findall(r"FilterModel::(\w+)", models):
            factors[name] = fval
    m_super = re.search(r"pub const SUPER_LP24_TYPE_SCALE:\s*f32\s*=\s*([\d.]+);", src)
    if not m_super:
        raise ValueError(f"SUPER_LP24_TYPE_SCALE not found in {path}")
    return factors, float(m_super.group(1))


def parse_morph_write_formulas(path: Path = MORPH_FIELDS_RS) -> dict[str, bool]:
    """Verify slot 1, 5, and 6 write formulas directly in `synth_morph_fields.rs`."""
    src = path.read_text(encoding="utf-8")
    slot1 = bool(re.search(r"\b1\s*=>\s*synth\.resonance\s*=\s*norm\s*,", src))
    slot5 = bool(
        re.search(r"\b5\s*=>\s*synth\.osc_env_amount\s*=\s*norm\s*\*\s*2\.0\s*-\s*1\.0\s*,", src)
    )
    slot6 = bool(
        re.search(
            r"_\s*=>\s*synth\.arp_range_morphed\s*=\s*Some\(\(norm\.clamp\(0\.0,\s*1\.0\)\s*\*\s*127\.0\)\.round\(\)\s*as\s*u8\)",
            src,
        )
    )
    if not (slot1 and slot5 and slot6):
        raise ValueError(
            f"unexpected write_field formula(s) in {path}: "
            f"slot1={slot1} slot5={slot5} slot6={slot6}"
        )
    return {"slot1_res": slot1, "slot5_osc_env": slot5, "slot6_arp_range_round": slot6}


def round_half_up_nonneg(value: float) -> int:
    """Mirror Rust `f32::round()` (half away from zero) for non-negative values."""
    return math.floor(value + 0.5)


def check_arp_span_brackets(
    knots: list[tuple[float, float]], json_path: Path = ARP_RANGE_JSON
) -> dict[str, int]:
    """Check `SPAN_KNOTS` monotonicity and brackets derived from `arp-fw-range.json`."""
    data = json.loads(json_path.read_text(encoding="utf-8"))
    rows = data["rows"]
    monotonic_bad = 0
    last = -1.0
    for r in range(128):
        s = eval_span(knots, float(r))
        if s < last:
            monotonic_bad += 1
        last = s

    bracket_bad = 0
    for row in rows:
        keys = row["keys"]
        lowest = min(keys)
        played = set(row["notes"])
        wrapped = lowest in played
        span = eval_span(knots, float(row["range_raw"]))
        for k in range(1, 5):
            for n in keys:
                note = n + 12 * k
                if note > 127:
                    continue
                offset = note - lowest
                in_pool = note in played
                if in_pool and not (offset < span):
                    bracket_bad += 1
                elif wrapped and (not in_pool) and (offset < span):
                    bracket_bad += 1
    return {"rows": len(rows), "monotonic_bad": monotonic_bad, "bracket_bad": bracket_bad}


def check_arp_range_steps(
    params: tuple[int, int, int], csv_path: Path = ARP_RANGE_SPAN_CSV
) -> dict[str, int]:
    """Check `range_steps` against all 128 rows of `arp-range-span.csv`."""
    div, max_k, per_oct = params
    rows = 0
    bad = 0
    with csv_path.open(encoding="utf-8") as f:
        for row in csv.DictReader(f):
            raw = int(row["raw"])
            top = int(row["top_note"])
            k = min(raw // div, max_k)
            octs = k // per_oct + 1
            extra = k % per_oct
            pool = [n + 12 * j for j in range(octs) for n in range(60, 72)]
            pool.extend(n + 12 * octs for n in range(60, 60 + extra))
            if max(pool) != top:
                bad += 1
            rows += 1
    return {"rows": rows, "bad": bad}


def check_res_position(csv_path: Path = RES_POSITION_CSV) -> dict[str, float | int]:
    """Check `128 * knob / 127` against `synth-res-position.csv`."""
    rows = 0
    max_err = 0.0
    bad = 0
    with csv_path.open(encoding="utf-8") as f:
        for row in csv.DictReader(f):
            knob = int(row["knob"])
            settled = float(row["settled"])
            err = abs(128.0 * knob / 127.0 - settled)
            max_err = max(max_err, err)
            if err > 0.001:
                bad += 1
            rows += 1
    return {"rows": rows, "bad": bad, "max_err": max_err}


def check_res_recall(csv_path: Path = RES_RECALL_CSV) -> dict[str, int]:
    """Check `stored == recalled` for every row of `synth-res-recall.csv`."""
    rows = 0
    bad = 0
    with csv_path.open(encoding="utf-8") as f:
        for row in csv.DictReader(f):
            if int(row["stored"]) != int(row["recalled"]):
                bad += 1
            rows += 1
    return {"rows": rows, "bad": bad}


def check_res_morph_law(csv_path: Path = MORPH_LAW_CSV) -> dict[str, float | int]:
    """Check edit-store morph additivity of `Edt_Syn_kFltRes` in `morph-fw-law.csv`."""
    rows = 0
    bad = 0
    max_err = 0.0
    with csv_path.open(encoding="utf-8") as f:
        for row in csv.DictReader(f):
            if row["name"] != "Edt_Syn_kFltRes":
                continue
            store = row["store"]
            if store not in RES_MORPH_STORES:
                bad += 1
                rows += 1
                continue
            base, dw, da, dp = RES_MORPH_STORES[store]
            w = a = p = 0.0
            for part in row["scenario"].split(","):
                k, v = part.split(":")
                vi = int(v)
                frac = 1.0 if vi == 127 else vi / 128.0
                if k == "wheel":
                    w = frac
                elif k == "at":
                    a = frac
                elif k == "pedal":
                    p = frac
            pred = max(0.0, min(127.0, base + dw * w + da * a + dp * p))
            err = abs(pred - float(row["value"]))
            max_err = max(max_err, err)
            if err > 0.0001:
                bad += 1
            rows += 1
    return {"rows": rows, "bad": bad, "max_err": max_err}


def check_osc_env_morph(csv_path: Path = MORPH_OSC_ENV_CSV) -> dict[str, int]:
    """Check `morph-fw-osc-env.csv` dispatch parity (all rows) and DSP parity (wheel-only)."""
    rows = 0
    bad_disp = 0
    wheel_rows = 0
    bad_wheel_dsp = 0
    at_divergent = 0
    with csv_path.open(encoding="utf-8") as f:
        for row in csv.DictReader(f):
            law = float(row["law"])
            disp = float(row["dispatch"])
            dsp = float(row["dsp_steps"])
            if abs(law - disp) > 1e-4:
                bad_disp += 1
            if "at:127" in row["scenario"]:
                if abs(law - dsp) > 1e-4:
                    at_divergent += 1
            else:
                wheel_rows += 1
                if abs(law - dsp) > 1e-4:
                    bad_wheel_dsp += 1
            rows += 1
    return {
        "rows": rows,
        "bad_disp": bad_disp,
        "wheel_rows": wheel_rows,
        "bad_wheel_dsp": bad_wheel_dsp,
        "at_divergent": at_divergent,
    }


def check_arp_range_morph(csv_path: Path = MORPH_ARP_RANGE_CSV) -> dict[str, int]:
    """Check half-up rounding cases (morph-census.md s6) and CSV presence."""
    cases = [(7.0, 7), (7.25, 7), (7.5, 8), (7.75, 8)]
    round_bad = sum(1 for val, want in cases if round_half_up_nonneg(val) != want)
    csv_rows = 0
    with csv_path.open(encoding="utf-8") as f:
        for row in csv.DictReader(f):
            if row["name"] == "Edt_Syn_kArpRange":
                csv_rows += 1
    return {"round_cases": len(cases), "round_bad": round_bad, "csv_rows": csv_rows}


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--code", type=Path, help="Optional OS v1.66 bank0_CODE.bin (not required)")
    args = ap.parse_args(argv)

    if args.code is not None and not args.code.is_file():
        print(f"ERROR: --code path not found: {args.code}", file=sys.stderr)
        return 2

    knots = parse_span_knots()
    range_params = parse_range_steps_params()
    p_factors, super_lp24 = parse_p_type_factors()
    morph_ok = parse_morph_write_formulas()

    span_res = check_arp_span_brackets(knots)
    steps_res = check_arp_range_steps(range_params)
    res_pos = check_res_position()
    res_rec = check_res_recall()
    res_morph = check_res_morph_law()
    osc_env = check_osc_env_morph()
    arp_morph = check_arp_range_morph()

    print(
        f"arp_pool SPAN_KNOTS: rows={span_res['rows']} "
        f"monotonic_bad={span_res['monotonic_bad']} bracket_bad={span_res['bracket_bad']}"
    )
    print(
        f"arp_pool range_steps: params={range_params} "
        f"rows={steps_res['rows']} bad={steps_res['bad']}"
    )
    print(f"p_type (EMPIRICAL): factors={p_factors} super_lp24={super_lp24}")
    print(f"synth_morph_fields formulas: {morph_ok}")
    print(
        f"res position: rows={res_pos['rows']} bad={res_pos['bad']} "
        f"max_err={res_pos['max_err']:.6f}"
    )
    print(f"res recall: rows={res_rec['rows']} bad={res_rec['bad']}")
    print(
        f"res morph law: rows={res_morph['rows']} bad={res_morph['bad']} "
        f"max_err={res_morph['max_err']:.6f}"
    )
    print(
        f"osc_env morph: rows={osc_env['rows']} bad_disp={osc_env['bad_disp']} "
        f"wheel_rows={osc_env['wheel_rows']} bad_wheel_dsp={osc_env['bad_wheel_dsp']} "
        f"at_divergent={osc_env['at_divergent']}"
    )
    print(
        f"arp_range morph: round_cases={arp_morph['round_cases']} "
        f"round_bad={arp_morph['round_bad']} csv_rows={arp_morph['csv_rows']}"
    )

    ok = (
        span_res["monotonic_bad"] == 0
        and span_res["bracket_bad"] == 0
        and steps_res["bad"] == 0
        and res_pos["bad"] == 0
        and res_rec["bad"] == 0
        and res_morph["bad"] == 0
        and osc_env["bad_disp"] == 0
        and osc_env["bad_wheel_dsp"] == 0
        and arp_morph["round_bad"] == 0
        and arp_morph["csv_rows"] >= 2
    )
    if args.code is None:
        print("SKIP: --code not supplied (all checks verified from repo sources & data)")
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
