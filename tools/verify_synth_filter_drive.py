#!/usr/bin/env python3
"""Verify constants in fw_filter_law.rs, fw_ladder_law.rs, and fw_voice_drive.rs.

Parses every constant directly from the Rust source files (never duplicates literals) and checks
them against:
  - committed CSV tables in ``docs/research/data/`` (always run),
  - unpacked ARM code ``bank0_CODE.bin`` for the Filter Drive word records (optional default,
    clean SKIP if absent, explicit error if ``--bank0-code`` points to a missing file),
  - PNO core 2 SRAM ``core2_sram.bin`` for all 1,025 words of both Drive curves (optional default,
    clean SKIP if absent, explicit error if ``--pno-core2-sram`` points to a missing file).

No firmware bytes or disassembly are stored here (D20, D128).
"""

from __future__ import annotations

import argparse
import csv
import math
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "docs/research/data"

RS_FILTER_LAW = ROOT / "crates/nord-core/src/synth/fw_filter_law.rs"
RS_LADDER_LAW = ROOT / "crates/nord-core/src/synth/fw_ladder_law.rs"
RS_VOICE_DRIVE = ROOT / "crates/nord-core/src/synth/fw_voice_drive.rs"

DEFAULT_BANK0_CODE = Path(r"C:\dev\nord-stage-4-emulator\target\fw_unpacked\bank0_CODE.bin")
DEFAULT_PNO_CORE2_SRAM = Path(r"C:\dev\nord-stage-4-emulator\.reference\lle166\PNO\core2_sram.bin")

# Firmware frame rate F = 44,444,000 / 1024 (D211) and stage rate 2F (D116/D276).
FRAME_RATE_HZ = 44_444_000.0 / 1024.0
STAGE_RATE_HZ = 2.0 * FRAME_RATE_HZ
CUTOFF_KNOB0_HZ = 13.75

# Offsets in bank0_CODE.bin (OS v1.66) for 12-byte (flag, gain, level) Drive records.
BANK0_DRIVE_RECORDS_OFF = 0x2F_7290
# PNO core 2 SRAM word addresses (byte offset = addr * 4) for the two 1025-word Drive tables.
PNO_CURVE_OTHER_ADDR = 0x000B_02E8
PNO_CURVE_LADDER_ADDR = 0x000C_06DF
TABLE_HALF = 512


def _parse_f32_const(src: str, name: str) -> float:
    m = re.search(
        rf"(?:pub\s+)?const\s+{re.escape(name)}\s*:\s*f32\s*=\s*([0-9_.eE+-]+)\s*;",
        src,
    )
    if not m:
        raise ValueError(f"const {name}: f32 literal not found")
    return float(m.group(1).replace("_", ""))


def _parse_expr_const(src: str, name: str) -> str:
    m = re.search(
        rf"(?:pub\s+)?const\s+{re.escape(name)}\s*:\s*f32\s*=\s*([^;]+);",
        src,
    )
    if not m:
        raise ValueError(f"const {name}: f32 expression not found")
    return m.group(1).strip()


def _parse_pair_table(src: str, name: str, count: int) -> list[tuple[float, float]]:
    m = re.search(
        rf"const\s+{re.escape(name)}\s*:\s*\[\(f32,\s*f32\);\s*{count}\]\s*=\s*\[(.*?)\];",
        src,
        re.DOTALL,
    )
    if not m:
        raise ValueError(f"const {name}: [(f32, f32); {count}] not found")
    pairs = re.findall(r"\(\s*([0-9_.eE+-]+)\s*,\s*([0-9_.eE+-]+)\s*\)", m.group(1))
    if len(pairs) != count:
        raise ValueError(f"const {name}: expected {count} pairs, found {len(pairs)}")
    return [(float(a.replace("_", "")), float(b.replace("_", ""))) for a, b in pairs]


def _parse_curve(src: str, name: str) -> list[list[float]]:
    m = re.search(
        rf"const\s+{re.escape(name)}\s*:\s*Curve\s*=\s*\[(.*?)\];",
        src,
        re.DOTALL,
    )
    if not m:
        raise ValueError(f"const {name}: Curve not found")
    rows = re.findall(r"\[([^\[\]]+)\]", m.group(1))
    if len(rows) != 2:
        raise ValueError(f"const {name}: expected 2 rows, found {len(rows)}")
    out: list[list[float]] = []
    for row in rows:
        nums = [float(x.strip().replace("_", "")) for x in row.split(",") if x.strip()]
        if len(nums) != 6:
            raise ValueError(f"const {name}: expected 6 coefficients per row, found {len(nums)}")
        out.append(nums)
    return out


def _eval_curve(curve: list[list[float]], x: float) -> float:
    u = min(abs(x), 1.0)
    a, b1, b2, b3, b4, b5 = curve[1 if x < 0.0 else 0]
    y = a * math.tanh(u * (b1 + u * (b2 + u * (b3 + u * (b4 + u * b5)))))
    return math.copysign(y, x)


def _eval_expr(expr: str, env: dict[str, float]) -> float:
    expr_clean = re.sub(r"(?<=\d)_(?=\d)", "", expr)
    # Only allow simple arithmetic over known names and floats.
    if not re.fullmatch(r"[0-9A-Za-z_.+\-*/() ]+", expr_clean):
        raise ValueError(f"unsupported expression: {expr!r}")
    return float(eval(expr_clean, {"__builtins__": {}}, env))  # noqa: S307


def verify_filter_law(
    rs_path: Path = RS_FILTER_LAW, data_dir: Path = DATA
) -> tuple[bool, list[str]]:
    src = rs_path.read_text(encoding="utf-8")
    span = _parse_f32_const(src, "RES_POSITION_SPAN")
    centre = _parse_f32_const(src, "RES_POSITION_CENTRE")
    disp_over_nat = _parse_f32_const(src, "DISPLAY_OVER_NATURAL")
    unit_2f_base = _parse_f32_const(src, "UNIT_2F_BASE")
    env = {
        "DISPLAY_OVER_NATURAL": disp_over_nat,
        "RES_POSITION_SPAN": span,
        "RES_POSITION_CENTRE": centre,
        "UNIT_2F_BASE": unit_2f_base,
    }
    unit_f = _eval_expr(_parse_expr_const(src, "UNIT_F"), env)
    unit_2f = _eval_expr(_parse_expr_const(src, "UNIT_2F"), env)

    msgs: list[str] = []
    ok = True

    # 1. Resonance position against synth-res-settled.csv (128 knobs).
    res_csv = data_dir / "synth-res-settled.csv"
    worst_res = 0.0
    n_res = 0
    with res_csv.open(encoding="utf-8") as fh:
        for row in csv.reader(fh):
            if n_res == 0 and row[0] == "knob":
                continue
            knob, pos = float(row[0]), float(row[1])
            got = min(centre + span * (knob / 127.0 - 0.5), 127.999)
            worst_res = max(worst_res, abs(got - pos))
            n_res += 1
    passed = n_res == 128 and worst_res < 0.04
    ok &= passed
    msgs.append(
        f"filter_law res_position: {'PASS' if passed else 'FAIL'} "
        f"n={n_res} max_err={worst_res:.4f} (tol < 0.04)"
    )

    # 2. DISPLAY_OVER_NATURAL mean check against synth-cutoff-voice-law.csv (knobs 8..=116).
    voice_csv = data_dir / "synth-cutoff-voice-law.csv"
    ratios: list[float] = []
    with voice_csv.open(encoding="utf-8") as fh:
        for r in csv.DictReader(fh):
            knob = int(r["knob"])
            if 8 <= knob <= 116:
                ratios.append(float(r["display_over_natural"]))
    mean_ratio = sum(ratios) / len(ratios)
    ratio_err = abs(mean_ratio - disp_over_nat)
    passed = len(ratios) == 109 and ratio_err < 0.002
    ok &= passed
    msgs.append(
        f"filter_law display_over_natural: {'PASS' if passed else 'FAIL'} "
        f"n={len(ratios)} csv_mean={mean_ratio:.4f} rs={disp_over_nat:.4f} "
        f"range=[{min(ratios):.4f},{max(ratios):.4f}] err={ratio_err:.4f} (EMPIRICAL probe +25ct)"
    )

    # 3. UNIT_2F_BASE against synth-cutoff-env-oracle.csv base rows (knobs 0..=114).
    env_csv = data_dir / "synth-cutoff-env-oracle.csv"
    worst_unit = 0.0
    n_base = 0
    with env_csv.open(encoding="utf-8") as fh:
        for r in csv.DictReader(fh):
            if r["kind"] != "base":
                continue
            knob = float(r["cutoff_knob"])
            if knob > 114.0:
                continue
            oracle_r = float(r["oracle_r"])
            corner = STAGE_RATE_HZ * math.atan(oracle_r) / math.pi
            panel = CUTOFF_KNOB0_HZ * (2.0 ** (knob / 12.0))
            worst_unit = max(worst_unit, abs(corner / panel / unit_2f_base - 1.0))
            n_base += 1
    passed = n_base == 20 and worst_unit < 5e-5
    ok &= passed
    msgs.append(
        f"filter_law unit_2f_base: {'PASS' if passed else 'FAIL'} "
        f"n={n_base} max_rel_err={worst_unit:.6f} (tol < 5e-5)"
    )

    # 4. UNIT_2F / UNIT_F == 2.0
    passed = abs(unit_2f / unit_f - 2.0) < 1e-6
    ok &= passed
    msgs.append(
        f"filter_law unit_ratio: {'PASS' if passed else 'FAIL'} "
        f"UNIT_2F/UNIT_F={unit_2f / unit_f:.6f}"
    )

    return ok, msgs


def verify_ladder_law(
    rs_path: Path = RS_LADDER_LAW, data_dir: Path = DATA
) -> tuple[bool, list[str]]:
    src = rs_path.read_text(encoding="utf-8")
    knob_max = _parse_f32_const(src, "LADDER_KNOB_MAX")
    compat_expr = _parse_expr_const(src, "COMPAT_POLE_SCALE")
    compat = _eval_expr(compat_expr, {"FW_STAGE_RATE_HZ": STAGE_RATE_HZ})

    msgs: list[str] = []
    ok = True

    law_csv = data_dir / "synth-ladder-law.csv"
    with law_csv.open(encoding="utf-8") as fh:
        rows = list(csv.DictReader(fh))
    max_csv_knob = max(float(r["knob"]) for r in rows)
    passed = abs(knob_max - max_csv_knob) < 1e-6
    ok &= passed
    msgs.append(
        f"ladder_law knob_max: {'PASS' if passed else 'FAIL'} rs={knob_max} csv_max={max_csv_knob}"
    )

    expected_compat = 48_000.0 / STAGE_RATE_HZ
    passed = abs(compat - expected_compat) < 1e-7 and abs(compat - 0.5530) < 1e-3
    ok &= passed
    msgs.append(
        f"ladder_law compat_pole_scale: {'PASS' if passed else 'FAIL'} "
        f"rs={compat:.6f} expected={expected_compat:.6f} (clip acceptance remains EMPIRICAL)"
    )

    return ok, msgs


def verify_voice_drive_csv(data_dir: Path = DATA) -> tuple[bool, list[str]]:
    csv_path = data_dir / "synth-drive-units-fm-wave.csv"
    by_key: dict[tuple[str, int, str], dict[str, float]] = {}
    with csv_path.open(encoding="utf-8") as fh:
        for r in csv.DictReader(fh):
            key = (r["program"], int(r["drive"]), r["side"])
            by_key[key] = {
                "level": float(r["level_over_d0_db"]),
                "h2": float(r["h2_h1_db"]),
                "h3": float(r["h3_h1_db"]),
            }

    msgs: list[str] = []
    ok = True
    max_lvl = 0.0
    max_h2 = 0.0
    max_h3_d13 = 0.0
    for prog in ("Bank_F__Dreamy_Syn_Tines", "Bank_B__Dyn_FM_Keys"):
        for d in range(4):
            lle = by_key[(prog, d, "lle")]
            nat = by_key[(prog, d, "native")]
            max_lvl = max(max_lvl, abs(nat["level"] - lle["level"]))
            max_h2 = max(max_h2, abs(nat["h2"] - lle["h2"]))
            if d >= 1:
                max_h3_d13 = max(max_h3_d13, abs(nat["h3"] - lle["h3"]))
    # Tolerance includes 1e-6 for IEEE-754 subtraction of 1-decimal CSV strings.
    passed = max_lvl <= 0.4 + 1e-6 and max_h2 <= 0.4 + 1e-6 and max_h3_d13 <= 0.6 + 1e-6
    ok &= passed
    msgs.append(
        f"voice_drive fm_wave_csv: {'PASS' if passed else 'FAIL'} "
        f"max_lvl={max_lvl:.1f}dB max_h2={max_h2:.1f}dB max_h3(d1-3)={max_h3_d13:.1f}dB (EMPIRICAL)"
    )

    # Outlier check: FM Cloud Whl h2 already differs at Drive 0 (not Drive's fault).
    cloud_h2_d0 = abs(
        by_key[("Bank_B__FM_Cloud_Whl", 0, "native")]["h2"]
        - by_key[("Bank_B__FM_Cloud_Whl", 0, "lle")]["h2"]
    )
    msgs.append(
        f"voice_drive fm_cloud_whl_outlier: INFO d0_h2_gap={cloud_h2_d0:.1f}dB "
        "(source mismatch, not Drive)"
    )
    return ok, msgs


def verify_voice_drive_bank0(
    rs_path: Path = RS_VOICE_DRIVE,
    bank0_path: Path | None = None,
    explicit: bool = False,
) -> tuple[bool, list[str]]:
    path = bank0_path if bank0_path is not None else DEFAULT_BANK0_CODE
    if not path.is_file():
        if explicit:
            return False, [f"voice_drive bank0_code: FAIL missing explicit file: {path}"]
        return True, [f"voice_drive bank0_code: SKIP default not found: {path}"]

    src = rs_path.read_text(encoding="utf-8")
    words = _parse_pair_table(src, "WORDS", 3)
    ladder_words = _parse_pair_table(src, "LADDER_WORDS", 4)
    code = path.read_bytes()

    ok = True
    msgs: list[str] = []

    def f32_bits(x: float) -> int:
        return struct.unpack("<I", struct.pack("<f", x))[0]

    # Record 0: bypass (0, 0.5, 2.0)
    flag, gain_b, lvl_b = struct.unpack_from("<III", code, BANK0_DRIVE_RECORDS_OFF)
    if (flag, gain_b, lvl_b) != (0, f32_bits(0.5), f32_bits(2.0)):
        ok = False
        msgs.append(f"voice_drive bank0 rec0: FAIL flag={flag} gain={gain_b:#x} level={lvl_b:#x}")

    for k, (g, lv) in enumerate(words):
        flag, gain_b, lvl_b = struct.unpack_from(
            "<III", code, BANK0_DRIVE_RECORDS_OFF + 12 * (1 + k)
        )
        if (flag, gain_b, lvl_b) != (1, f32_bits(g), f32_bits(lv)):
            ok = False
            msgs.append(f"voice_drive bank0 WORDS[{k}]: FAIL mismatch at rec {1 + k}")

    for k, (g, lv) in enumerate(ladder_words):
        flag, gain_b, lvl_b = struct.unpack_from(
            "<III", code, BANK0_DRIVE_RECORDS_OFF + 12 * (4 + k)
        )
        if (flag, gain_b, lvl_b) != (1, f32_bits(g), f32_bits(lv)):
            ok = False
            msgs.append(f"voice_drive bank0 LADDER_WORDS[{k}]: FAIL mismatch at rec {4 + k}")

    if ok:
        msgs.append("voice_drive bank0_code: PASS 8/8 Drive records match IEEE-754 f32 bit-exact")
    return ok, msgs


def verify_voice_drive_curves(
    rs_path: Path = RS_VOICE_DRIVE,
    sram_path: Path | None = None,
    explicit: bool = False,
) -> tuple[bool, list[str]]:
    path = sram_path if sram_path is not None else DEFAULT_PNO_CORE2_SRAM
    if not path.is_file():
        if explicit:
            return False, [f"voice_drive curves: FAIL missing explicit file: {path}"]
        return True, [f"voice_drive curves: SKIP default not found: {path}"]

    src = rs_path.read_text(encoding="utf-8")
    curve_other = _parse_curve(src, "CURVE")
    curve_ladder = _parse_curve(src, "LADDER_CURVE")
    sram = path.read_bytes()

    def worst_err(curve: list[list[float]], base_addr: int) -> float:
        worst = 0.0
        for i in range(-TABLE_HALF, TABLE_HALF + 1):
            off = (base_addr + i) * 4
            want = struct.unpack_from("<f", sram, off)[0]
            got = _eval_curve(curve, i / TABLE_HALF)
            worst = max(worst, abs(got - want))
        return worst

    err_other = worst_err(curve_other, PNO_CURVE_OTHER_ADDR)
    err_ladder = worst_err(curve_ladder, PNO_CURVE_LADDER_ADDR)
    ok_other = err_other < 0.0054
    ok_ladder = err_ladder < 0.0026
    ok = ok_other and ok_ladder
    msgs = [
        f"voice_drive curve_other: {'PASS' if ok_other else 'FAIL'} "
        f"n=1025 max_err={err_other:.5f} (tol < 0.0054)",
        f"voice_drive curve_ladder: {'PASS' if ok_ladder else 'FAIL'} "
        f"n=1025 max_err={err_ladder:.5f} (tol < 0.0026)",
    ]
    return ok, msgs


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--bank0-code", type=Path, help="path to unpacked bank0_CODE.bin")
    ap.add_argument("--pno-core2-sram", type=Path, help="path to PNO core2_sram.bin")
    ns = ap.parse_args(argv)

    checks = [
        verify_filter_law(),
        verify_ladder_law(),
        verify_voice_drive_csv(),
        verify_voice_drive_bank0(bank0_path=ns.bank0_code, explicit=ns.bank0_code is not None),
        verify_voice_drive_curves(
            sram_path=ns.pno_core2_sram, explicit=ns.pno_core2_sram is not None
        ),
    ]
    all_ok = True
    for ok, msgs in checks:
        all_ok &= ok
        for m in msgs:
            print(m)
    return 0 if all_ok else 1


if __name__ == "__main__":
    sys.exit(main())
