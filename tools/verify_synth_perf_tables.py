#!/usr/bin/env python3
"""Verify ASSUMED/EMPIRICAL/VERIFIED claims in synth/perf.rs and synth_tables.rs.

Checks only derived numbers and ratios against committed data in ``docs/research/data/``
and (optionally) the local OS v1.66 ``bank0_CODE.bin``. Contains zero firmware bytes or
disassembly (D20/D128).

    uv run python tools/verify_synth_perf_tables.py
    uv run python tools/verify_synth_perf_tables.py \\
        --code target/fw_unpacked/bank0_CODE.bin
"""

from __future__ import annotations

import argparse
import csv
import json
import math
import re
import struct
import sys
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DATA_DIR = ROOT / "docs" / "research" / "data"
SYNTH_TABLES_RS = ROOT / "crates" / "nord-core" / "src" / "synth_tables.rs"
ARP_GATE_RS = ROOT / "crates" / "nord-core" / "src" / "synth" / "arp_gate.rs"

# OS v1.66 bank0_CODE.bin offsets (no firmware bytes committed).
UNISON_TABLE_OFFSET = 0x2F9EE8
LFO_PITCH_OFFSET = 0x2CA2C0
ARP_GRID_TABLE_OFFSET = 0x2BC3A8
ARP_LOAD_ADDRESS = 0xC0000000
ARP_GRID_COUNT = 18
ARP_UNIT = 65_536.0

EXPECTED_UNISON_COUNTS = [0, 2, 4, 4]
EXPECTED_ARP_POINTS = [4, 6, 8, 12, 16, 24, 32, 48, 64]
ANALOG_UNISON_PAN_CASES = (
    "pure_sine",
    "pure_triangle",
    "pure_saw",
    "pure_square",
    "cat1",
    "cat2",
    "shape_triangle",
    "shape_pulse",
    "sub",
)
SQRT2_MINUS_1 = math.sqrt(2.0) - 1.0
COS_PI_8 = math.cos(math.pi / 8.0)
SIN_PI_8 = math.sin(math.pi / 8.0)
INV_SQRT2 = 1.0 / math.sqrt(2.0)


@dataclass(frozen=True)
class CheckResult:
    name: str
    passed: bool
    max_error: float
    detail: str


def _rust(pattern: str, path: Path) -> re.Match[str]:
    """First match of `pattern` in the Rust source `path`; raise when it is gone."""
    m = re.search(pattern, path.read_text(encoding="utf-8"), re.S)
    if not m:
        raise ValueError(f"{pattern!r} not found in {path}")
    return m


def parse_unison_voice_count(rs_path: Path = SYNTH_TABLES_RS) -> list[int]:
    m = _rust(r"const UNISON_VOICE_COUNT: \[usize; 4\] = \[([^\]]+)\];", rs_path)
    return [int(v) for v in m.group(1).split(",")]


def parse_setting1_strong_left(rs_path: Path = SYNTH_TABLES_RS) -> list[bool]:
    """`strong_left` of the two partner voices (below, above) of Unison 1."""
    body = _rust(r"const UNISON_VOICES: .*?\[unity; 4\],\s*\[(.*?)\],", rs_path).group(1)
    return [v == "true" for v in re.findall(r"v\(0x[0-9a-f_]+, (true|false)\)", body)]


def check_rust_unison_and_gate(
    tables_rs: Path = SYNTH_TABLES_RS, gate_rs: Path = ARP_GATE_RS
) -> CheckResult:
    """The shipped constants the other checks compare the evidence with."""
    wrong: list[str] = []
    if parse_unison_voice_count(tables_rs) != EXPECTED_UNISON_COUNTS:
        wrong.append("UNISON_VOICE_COUNT")
    law = r"if firmware \{\s*\(2\.0 / count as f32\)\.sqrt\(\)\s*\}"
    if not re.search(law, tables_rs.read_text(encoding="utf-8")):
        wrong.append("unison_voice_gain firmware branch is not sqrt(2 / count)")
    if parse_setting1_strong_left(tables_rs) != [False, True]:
        wrong.append("UNISON_VOICES setting 1 polarity")
    num, den = _rust(r"const FIRMWARE_E_FRACTION: f32 = ([0-9.]+) / ([0-9.]+);", gate_rs).groups()
    if abs(float(num) / float(den) - 2.0 / 3.0) > 1e-9:
        wrong.append("FIRMWARE_E_FRACTION")
    detail = f"mismatches: {wrong}" if wrong else "Rust constants match the checked values"
    return CheckResult("rust_unison_and_gate", not wrong, float(len(wrong)), detail)


def check_unison_gain_from_p_words(csv_path: Path = DATA_DIR / "synth-p-words.csv") -> CheckResult:
    """Verify unison_voice_gain(count, true) = sqrt(2 / count) from synth-p-words.csv."""
    by_type: dict[int, dict[tuple[int, int], float]] = {}
    weight_rows: list[tuple[int, int, float]] = []
    with csv_path.open(encoding="utf-8", newline="") as f:
        for row in csv.DictReader(f):
            t = int(row["type"])
            a = int(row["a"])
            b = int(row["b"])
            p_idx = int(row["p_index"])
            val = float(row["value"])
            if p_idx == 16:
                by_type.setdefault(t, {})[(a, b)] = val
            elif b == 0 and a in (1, 2, 3) and p_idx in (-16, -14, -12, -10):
                weight_rows.append((t, p_idx, val))

    max_ratio_err = 0.0
    p16_types: set[int] = set()
    for t, entries in sorted(by_type.items()):
        base = entries.get((0, 0))
        if base is None or base == 0.0:
            continue
        has_unison = False
        for a in (2, 3):
            val = entries.get((a, 0))
            if val is not None:
                ratio = val / base
                max_ratio_err = max(max_ratio_err, abs(ratio - INV_SQRT2))
                has_unison = True
        if has_unison:
            p16_types.add(t)

    weights_err = 0.0
    checked_weights = 0
    other_weight_types: set[int] = set()
    for t, p_idx, val in weight_rows:
        expected = COS_PI_8 if p_idx in (-16, -12) else SIN_PI_8
        err = abs(val - expected)
        if t in p16_types:
            weights_err = max(weights_err, err)
            checked_weights += 1
        elif err > 1e-5:
            other_weight_types.add(t)

    max_err = max(max_ratio_err, weights_err)
    passed = (
        len(p16_types) == 36 and checked_weights > 0 and max_ratio_err < 1e-6 and weights_err < 1e-6
    )
    detail = (
        f"{len(p16_types)} types with a=2,3 P[16] delta: max ratio err={max_ratio_err:.2e} "
        f"vs 1/sqrt(2); {checked_weights} lane-weight rows: max err={weights_err:.2e} "
        f"vs (cos, sin)(pi/8); {len(other_weight_types)} SUPER/MULTI types differ"
    )
    return CheckResult("synth_p_words_unison_gain", passed, max_err, detail)


def check_unison_pan_setting1(
    csv_path: Path = DATA_DIR / "synth-unison-pan-lle.csv",
) -> CheckResult:
    """Verify Unison 1 strong_left polarity & weak/strong ratio from synth-unison-pan-lle.csv."""
    matched = 0
    total_analog = 0
    max_ratio_err = 0.0
    divergences: list[str] = []
    with csv_path.open(encoding="utf-8", newline="") as f:
        for row in csv.DictReader(f):
            case = row["case"]
            side = row["side"]
            strong = row["strong_channel"]
            ratio = float(row["weak_over_strong"])
            expected_strong = "right" if side == "below" else "left"
            if case in ANALOG_UNISON_PAN_CASES:
                total_analog += 1
                err = abs(ratio - SQRT2_MINUS_1)
                max_ratio_err = max(max_ratio_err, err)
                if strong == expected_strong and err < 0.002:
                    matched += 1
                else:
                    divergences.append(f"{case} h{row['harmonic']} {side}: {strong} {ratio:.4f}")
            elif strong != expected_strong or abs(ratio - SQRT2_MINUS_1) >= 0.002:
                divergences.append(f"{case} h{row['harmonic']} {side}: {strong} {ratio:.4f}")

    passed = total_analog > 0 and matched == total_analog
    detail = (
        f"analog/sub setting 1: {matched}/{total_analog} rows match "
        f"(below=right, above=left, max err={max_ratio_err:.4f} vs sqrt(2)-1); "
        f"{len(divergences)} non-analog/cat5/cat6/wave_0_0 divergences"
    )
    return CheckResult("synth_unison_pan_setting1", passed, max_ratio_err, detail)


def check_dual_gates_arm(
    json_path: Path = DATA_DIR / "arm-dsp-events-dual-gates.json",
) -> CheckResult:
    """Verify Dual Gates ARM probe: chord sent once, gate open ~2/3 of 125 ms step."""
    data = json.loads(json_path.read_text(encoding="utf-8"))
    layer = data["programs"][0]["layers"]["A"]
    voice_ons = layer["voice_on_ms"]
    edges = layer["gate_edges"]
    t_open = edges[0]["t_ms"]
    t_close = edges[1]["t_ms"]
    t_next = edges[2]["t_ms"]
    step_ms = t_next - t_open
    duty = (t_close - t_open) / step_ms
    err = abs(duty - (2.0 / 3.0))
    single_chord = len(voice_ons) >= 1 and all(t == voice_ons[0] for t in voice_ons)
    passed = single_chord and err < 0.01
    detail = (
        f"voice_on_ms={voice_ons} (single chord={single_chord}); "
        f"open {t_close - t_open:.1f}/{step_ms:.1f} ms = {duty:.4f} vs 2/3 (err={err:.4f})"
    )
    return CheckResult("dual_gates_arm_duty", passed, err, detail)


def check_arp_grid_csv(csv_path: Path = DATA_DIR / "arp-grid-steps.csv") -> CheckResult:
    """Verify arp-grid-steps.csv holds 9 straight + 9 2/3-gate grids spanning 32 units."""
    rows: list[dict[str, str]] = []
    with csv_path.open(encoding="utf-8", newline="") as f:
        rows = list(csv.DictReader(f))
    if len(rows) != ARP_GRID_COUNT:
        return CheckResult("arp_grid_csv", False, 1.0, f"expected 18 rows, got {len(rows)}")
    max_err = 0.0
    ok = True
    for r in rows:
        div = int(r["division"])
        gate = int(r["gate_grid"])
        pts = int(r["points"])
        span = int(r["span_units"])
        frac = float(r["second_point_fraction"])
        expected_frac = 2.0 / 3.0 if gate else 0.5
        err = abs(frac - expected_frac)
        max_err = max(max_err, err)
        if pts != EXPECTED_ARP_POINTS[div] or span != 32 or err > 1e-3:
            ok = False
    detail = f"18 rows, 9 divisions x 2 gate grids, span=32, max frac err={max_err:.4f}"
    return CheckResult("arp_grid_csv", ok, max_err, detail)


def parse_lfo_pitch_from_rs(rs_path: Path = SYNTH_TABLES_RS) -> list[float]:
    """Parse LFO_PITCH_SEMITONES array literal from synth_tables.rs."""
    text = rs_path.read_text(encoding="utf-8")
    m = re.search(r"pub const LFO_PITCH_SEMITONES:\s*\[f32;\s*128\]\s*=\s*\[(.*?)\];", text, re.S)
    if not m:
        raise ValueError("LFO_PITCH_SEMITONES not found in synth_tables.rs")
    return [float(tok) for tok in m.group(1).replace("\n", " ").split(",") if tok.strip()]


def check_unison_voice_count_fw(code: bytes) -> CheckResult:
    """Verify UNISON_VOICE_COUNT = [0, 2, 4, 4] from bank0_CODE.bin @ 0x2f9ee8."""
    counts = [0]
    for r in range(3):
        vals = struct.unpack_from("<4f", code, UNISON_TABLE_OFFSET + 16 * r)
        non_unity = sum(1 for v in vals if abs(v - 1.0) > 1e-7)
        counts.append(non_unity)
    passed = counts == EXPECTED_UNISON_COUNTS
    detail = (
        f"counts={counts} vs expected={EXPECTED_UNISON_COUNTS} (offset 0x{UNISON_TABLE_OFFSET:x})"
    )
    return CheckResult("unison_voice_count_fw", passed, 0.0 if passed else 1.0, detail)


def check_lfo_pitch_table_fw(code: bytes, rs_path: Path = SYNTH_TABLES_RS) -> CheckResult:
    """Verify LFO_PITCH_SEMITONES matches bank0_CODE.bin @ 0x2ca2c0."""
    fw = struct.unpack_from("<128f", code, LFO_PITCH_OFFSET)
    rs = parse_lfo_pitch_from_rs(rs_path)
    max_err = max(abs(a - b) for a, b in zip(fw, rs))
    passed = len(rs) == 128 and max_err < 1e-5
    detail = f"128 entries vs 0x{LFO_PITCH_OFFSET:x}, max err={max_err:.2e}"
    return CheckResult("lfo_pitch_table_fw", passed, max_err, detail)


def check_arp_grid_fw(code: bytes, csv_path: Path = DATA_DIR / "arp-grid-steps.csv") -> CheckResult:
    """Cross-check bank0_CODE.bin @ 0x2bc3a8 grids against arp-grid-steps.csv."""
    with csv_path.open(encoding="utf-8", newline="") as f:
        csv_rows = list(csv.DictReader(f))
    max_err = 0.0
    ok = len(csv_rows) == ARP_GRID_COUNT
    for entry in range(ARP_GRID_COUNT):
        ptr = struct.unpack_from("<I", code, ARP_GRID_TABLE_OFFSET + 4 * entry)[0]
        at = ptr - ARP_LOAD_ADDRESS
        count = struct.unpack_from("<I", code, at)[0]
        pts = [struct.unpack_from("<I", code, at + 8 + 8 * i)[0] / ARP_UNIT for i in range(count)]
        pair = pts[2] - pts[0]
        span = round(pair * count / 2)
        frac = (pts[1] - pts[0]) / pair
        row = csv_rows[entry]
        err = abs(frac - float(row["second_point_fraction"]))
        max_err = max(max_err, err)
        if count != int(row["points"]) or span != int(row["span_units"]) or err > 1e-4:
            ok = False
    detail = f"18 grids at 0x{ARP_GRID_TABLE_OFFSET:x} vs csv, max frac err={max_err:.2e}"
    return CheckResult("arp_grid_fw", ok, max_err, detail)


def run_all(code_path: Path | None = None) -> list[CheckResult]:
    results = [
        check_rust_unison_and_gate(),
        check_unison_gain_from_p_words(),
        check_unison_pan_setting1(),
        check_dual_gates_arm(),
        check_arp_grid_csv(),
    ]
    if code_path is not None and code_path.is_file():
        code = code_path.read_bytes()
        results.extend(
            [
                check_unison_voice_count_fw(code),
                check_lfo_pitch_table_fw(code),
                check_arp_grid_fw(code),
            ]
        )
    return results


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--code", type=Path, default=None, help="Path to local OS v1.66 bank0_CODE.bin")
    ns = ap.parse_args(argv)
    if ns.code is not None and not ns.code.is_file():
        print(f"error: --code {ns.code} is not a file")
        return 1
    results = run_all(ns.code)
    for r in results:
        status = "PASS" if r.passed else "FAIL"
        print(f"[{status}] {r.name}: {r.detail}")
    return 0 if all(r.passed for r in results) else 1


if __name__ == "__main__":
    sys.exit(main())
