#!/usr/bin/env python3
"""Verify B3 organ tables in `crates/nord-core/src/organ/` against derived CSVs and local firmware.

Checks (no firmware required for the CSV checks; pass `--pno` / `--bank0` for firmware checks):
- `b3_wheels.rs`:
  - `PHASE_INC` (12 words) vs `PNO/core1_sram.bin` `DM 0x95172..0x9517D` (exact u32 match)
  - `FINE_WORD` vs `PNO/core1_sram.bin` `DM 0xB33B8` (exact u32 match)
  - `ARM_FINE_WORD` vs `bank0_CODE.bin` `0x27D9D8 + 4 * 0x1F3` (`table[0x1F3] << 8`, exact)
  - `PHASE_INC` + `FINE_WORD` vs `docs/research/data/b3-generator-gains.csv` (81 frequency rows)
  - `AMP_T1/T2/T3` + `PHASE_T1/T2/T3` vs `PNO/core1_sram.bin` `0xB314B`, `0xB31CC`, `0xB324D`
- `b3_keys.rs`:
  - `WHEEL_GAIN` (80 entries, wheels 12..91) vs `docs/research/data/keydown-b3-wheels.csv` (44)
  - `WHEEL_GAIN` vs `gen_weight(wheel + 12, 1)` from `bank0_CODE.bin` (`0x27B7FC`, `0x2B04D4`)
  - `KEY_NOTES` / `KEY_W` (24 keys x 4 footages) vs `docs/research/data/b3-key-weights.csv`
- `b3_tail.rs`:
  - `TAIL_DB` (34 points) vs `docs/research/data/b3-tail-gain.csv`

No raw firmware bytes or disassembly are stored here or printed (D20/D128).
"""

from __future__ import annotations

import argparse
import csv
import math
import re
import struct
import sys
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ORGAN_DIR = ROOT / "crates" / "nord-core" / "src" / "organ"
DATA_DIR = ROOT / "docs" / "research" / "data"

# PNO core 1 DM word addresses (OS v1.66)
PHASE_INC_DM = 0x95172
FINE_WORD_DM = 0xB33B8
WHEEL_TABLE_DMS = (
    ("AMP_T1", "PHASE_T1", 0xB314B, 4.3e-3),
    ("AMP_T2", "PHASE_T2", 0xB31CC, 5.0e-6),
    ("AMP_T3", "PHASE_T3", 0xB324D, 2.0e-6),
)

# ARM bank0_CODE.bin byte offsets (OS v1.66; v1.68 shifts by +0x368)
ARM_TUNE_TABLE_OFF = 0x27D9D8
ARM_FINE_INDEX = 0x1F3
CB_TABLE_OFF = 0x27B7FC
CURVE_TABLE_OFF = 0x2B04D4
WHEELS_TABLE_LEN = 103
CURVE_TABLE_LEN = 100

DEFAULT_PNO = ROOT / ".reference" / "lle166" / "PNO" / "core1_sram.bin"
DEFAULT_BANK0 = ROOT / "target" / "fw_unpacked" / "bank0_CODE.bin"

# Legacy table (`WHEEL_GAIN_LEGACY`) retains the 13 wheels that did not match
# `gen_weight(wheel + 12, 1)` within 6e-5:
# - 7 wheels held `held=2` (second write) instead of `held=1`
# - 6 wheels held old interpolated / clamped / oracle-median values
# - wheel 91 maps to index 103, past the 103-entry b/c table (0..=102)
KNOWN_HELD2_WHEELS = frozenset({13, 14, 15, 17, 18, 20, 22})
KNOWN_INTERP_DIVERGENT_WHEELS = frozenset({50, 58, 86, 87, 89, 90})
WHEEL_GAIN_TOL = 6e-5


@dataclass(frozen=True)
class CheckResult:
    name: str
    ok: bool
    detail: str


def _parse_int_array(src: str, pattern: str) -> list[int]:
    m = re.search(pattern, src, re.S)
    if not m:
        raise ValueError(f"pattern not found: {pattern}")
    return [int(tok.strip().replace("_", ""), 0) for tok in m.group(1).split(",") if tok.strip()]


def _parse_float_array(src: str, pattern: str) -> list[float]:
    m = re.search(pattern, src, re.S)
    if not m:
        raise ValueError(f"pattern not found: {pattern}")
    return [float(tok.strip().replace("_", "")) for tok in m.group(1).split(",") if tok.strip()]


def _parse_phase_literal(tok: str) -> float:
    tok = tok.strip()
    special = {
        "-FRAC_PI_2": -math.pi / 2.0,
        "FRAC_PI_2": math.pi / 2.0,
        "-PI": -math.pi,
        "PI": math.pi,
    }
    if tok in special:
        return special[tok]
    return float(tok.replace("_", ""))


def parse_b3_wheels(src: str) -> dict:
    phase_inc = _parse_int_array(src, r"pub const PHASE_INC: \[u32; 12\] = \[(.*?)\];")
    fine_m = re.search(r"pub const FINE_WORD: u64 = (0x[0-9A-Fa-f_]+);", src)
    arm_fine_m = re.search(r"pub const ARM_FINE_WORD: u64 = (0x[0-9A-Fa-f_]+);", src)
    if not fine_m or not arm_fine_m:
        raise ValueError("FINE_WORD or ARM_FINE_WORD not found in b3_wheels.rs")
    harmonics: dict[str, tuple[list[float], list[float]]] = {}
    for amp_name, ph_name, _, _ in WHEEL_TABLE_DMS:
        amps = _parse_float_array(src, rf"const {amp_name}: \[f64; HARMONICS\] = \[(.*?)\];")
        pm = re.search(rf"const {ph_name}: \[f64; HARMONICS\] = \[(.*?)\];", src, re.S)
        if not pm:
            raise ValueError(f"{ph_name} not found")
        phs = [_parse_phase_literal(t) for t in pm.group(1).split(",") if t.strip()]
        harmonics[amp_name] = (amps, phs)
    return {
        "phase_inc": phase_inc,
        "fine_word": int(fine_m.group(1).replace("_", ""), 16),
        "arm_fine_word": int(arm_fine_m.group(1).replace("_", ""), 16),
        "harmonics": harmonics,
    }


def parse_b3_keys(src: str) -> dict:
    gains = _parse_float_array(src, r"pub const WHEEL_GAIN: \[f32; 80\] = \[(.*?)\];")
    legacy = _parse_float_array(src, r"pub const WHEEL_GAIN_LEGACY: \[f32; 80\] = \[(.*?)\];")
    captured = _parse_int_array(src, r"pub const A_CAPTURED_WHEELS: \[u8; 44\] = \[(.*?)\];")
    notes = _parse_int_array(src, r"pub\(super\) const KEY_NOTES: \[u8; 24\] = \[(.*?)\];")
    mw = re.search(r"pub\(super\) const KEY_W: \[\[f32; 4\]; 24\] = \[(.*?)\];\s*\n", src, re.S)
    if not mw:
        raise ValueError("KEY_W not found in b3_keys.rs")
    key_w = [
        [float(v.strip()) for v in row.split(",") if v.strip()]
        for row in re.findall(r"\[([\d.,\s]+)\]", mw.group(1))
    ]
    return {
        "wheel_gain": gains,
        "wheel_gain_legacy": legacy,
        "captured": captured,
        "key_notes": notes,
        "key_w": key_w,
    }


def parse_b3_tail(src: str) -> list[tuple[float, float]]:
    m = re.search(r"pub\(super\) const TAIL_DB: \[\(f32, f32\); 34\] = \[(.*?)\];", src, re.S)
    if not m:
        raise ValueError("TAIL_DB not found in b3_tail.rs")
    return [(float(a), float(b)) for a, b in re.findall(r"\(([\d.]+),\s*([-\d.]+)\)", m.group(1))]


def note_step(phase_inc: list[int], fine_word: int, note: int) -> int:
    """SHARC `ssfr` pitch step: `((inc * fine_word + 2^30) >> 31) << (note // 12)`."""
    base = ((phase_inc[note % 12] * fine_word) + (1 << 30)) >> 31
    return base << (note // 12)


def reconstruct_table(amps: list[float], phases: list[float], points: int = 129) -> list[float]:
    n = points - 1
    out = []
    for i in range(points):
        p = i / n
        out.append(
            sum(
                a * math.cos(2.0 * math.pi * (h + 1) * p + ph)
                for h, (a, ph) in enumerate(zip(amps, phases))
            )
        )
    return out


def gen_weight_f32(
    c: list[int], b: list[int], curve: list[int], wheel_idx: int, held: int
) -> float:
    """Model of `b3_bass_alloc::gen_weight(t, wheel, held)` as float."""
    taken = curve[held] * b[wheel_idx]
    return ((0x7F00 - taken + 0x80) * c[wheel_idx]) / float(1 << 23)


def check_generator_csv(wheels: dict, csv_path: Path) -> CheckResult:
    with csv_path.open(encoding="utf-8", newline="") as fh:
        rows = [r for r in csv.DictReader(fh) if r.get("freq_cycles_per_call")]
    max_rel = 0.0
    max_col_rel = 0.0
    for r in rows:
        note = int(r["note"])
        oracle_f = float(r["freq_cycles_per_call"])
        model_f = note_step(wheels["phase_inc"], wheels["fine_word"], note) / float(1 << 32)
        max_rel = max(max_rel, abs(model_f / oracle_f - 1.0))
        if r.get("rel_err_vs_model"):
            max_col_rel = max(max_col_rel, abs(float(r["rel_err_vs_model"])))
    ok = len(rows) == 81 and max_rel < 1e-7
    return CheckResult(
        "PHASE_INC vs b3-generator-gains.csv",
        ok,
        f"{len(rows)} rows, max_rel={max_rel:.3e} (9-digit CSV), col_max_rel={max_col_rel:.3e}",
    )


def check_captured_wheels_csv(keys: dict, csv_path: Path) -> CheckResult:
    with csv_path.open(encoding="utf-8", newline="") as fh:
        rows = list(csv.DictReader(fh))
    captured = set(keys["captured"])
    max_err = 0.0
    missing = []
    for r in rows:
        w = int(r["wheel"])
        want = float(r["float"])
        if w not in captured:
            missing.append(w)
        max_err = max(max_err, abs(keys["wheel_gain"][w - 12] - want))
    ok = len(rows) == len(captured) == 44 and not missing and max_err < WHEEL_GAIN_TOL
    return CheckResult(
        "WHEEL_GAIN captured vs keydown-b3-wheels.csv",
        ok,
        f"{len(rows)} wheels, max_err={max_err:.3e}, missing={missing}",
    )


def check_key_weights_csv(keys: dict, csv_path: Path) -> CheckResult:
    with csv_path.open(encoding="utf-8", newline="") as fh:
        rows = list(csv.DictReader(fh))
    cols = ("w16", "w5_1_3", "w8", "w4")
    max_err = 0.0
    note_mismatch = 0
    for r, note, kw in zip(rows, keys["key_notes"], keys["key_w"]):
        if int(r["note"]) != note:
            note_mismatch += 1
        for c, col in enumerate(cols):
            max_err = max(max_err, abs(kw[c] - float(r[col])))
    ok = len(rows) == 24 and note_mismatch == 0 and max_err <= 1e-6
    return CheckResult(
        "KEY_W vs b3-key-weights.csv",
        ok,
        f"{len(rows)} keys, max_err={max_err:.3e}",
    )


def check_tail_csv(tail_db: list[tuple[float, float]], csv_path: Path) -> CheckResult:
    with csv_path.open(encoding="utf-8", newline="") as fh:
        rows = [(float(r["hz"]), float(r["gain_db"])) for r in csv.DictReader(fh)]
    max_hz = max(abs(a[0] - b[0]) for a, b in zip(tail_db, rows))
    max_db = max(abs(a[1] - b[1]) for a, b in zip(tail_db, rows))
    ok = len(tail_db) == len(rows) == 34 and max_hz < 0.01 and max_db < 0.01
    return CheckResult(
        "TAIL_DB vs b3-tail-gain.csv",
        ok,
        f"{len(rows)} pts, max_hz_err={max_hz:.4f}, max_db_err={max_db:.4f}",
    )


def check_pno_sram(wheels: dict, pno_bytes: bytes) -> list[CheckResult]:
    def rd_u32(addr: int) -> int:
        return struct.unpack_from("<I", pno_bytes, 4 * addr)[0]

    def rd_f32(addr: int) -> float:
        return struct.unpack_from("<f", pno_bytes, 4 * addr)[0]

    results: list[CheckResult] = []
    fw_inc = [rd_u32(PHASE_INC_DM + i) for i in range(12)]
    results.append(
        CheckResult(
            "PHASE_INC vs PNO DM 0x95172..0x9517D",
            fw_inc == wheels["phase_inc"],
            f"{sum(a == b for a, b in zip(fw_inc, wheels['phase_inc']))}/12 exact",
        )
    )
    fw_fine = rd_u32(FINE_WORD_DM)
    results.append(
        CheckResult(
            "FINE_WORD vs PNO DM 0xB33B8",
            fw_fine == wheels["fine_word"],
            f"code={wheels['fine_word']:#x} fw={fw_fine:#x}",
        )
    )
    for amp_name, _, dm_base, limit in WHEEL_TABLE_DMS:
        amps, phs = wheels["harmonics"][amp_name]
        recon = reconstruct_table(amps, phs)
        worst = max(abs(recon[i] - rd_f32(dm_base + i)) for i in range(129))
        results.append(
            CheckResult(
                f"{amp_name} vs PNO DM {dm_base:#x}",
                worst < limit,
                f"max_abs_err={worst:.3e} (limit {limit:.1e})",
            )
        )
    return results


def check_bank0_code(wheels: dict, keys: dict, bank0_bytes: bytes) -> list[CheckResult]:
    results: list[CheckResult] = []
    # Check ARM_FINE_WORD at v1.66 offset (or +0x368 for v1.68)
    arm_ok = any(
        wheels["arm_fine_word"]
        == (
            (
                struct.unpack_from(
                    "<I", bank0_bytes, ARM_TUNE_TABLE_OFF + shift + 4 * ARM_FINE_INDEX
                )[0]
                << 8
            )
            & 0xFFFFFFFF
        )
        for shift in (0, 0x368)
    )
    results.append(
        CheckResult(
            "ARM_FINE_WORD vs bank0_CODE 0x27D9D8[0x1F3]<<8",
            arm_ok,
            f"code={wheels['arm_fine_word']:#x}",
        )
    )
    # Audit all 80 WHEEL_GAIN entries vs gen_weight(wheel + 12, 1)
    c = [bank0_bytes[CB_TABLE_OFF + 2 * w] for w in range(WHEELS_TABLE_LEN)]
    b = [bank0_bytes[CB_TABLE_OFF + 2 * w + 1] for w in range(WHEELS_TABLE_LEN)]
    curve = [bank0_bytes[CURVE_TABLE_OFF + n] for n in range(CURVE_TABLE_LEN)]
    exact = 0
    div = []
    oob = []
    for i, got in enumerate(keys["wheel_gain"]):
        w = 12 + i
        idx = w + 12
        if idx >= WHEELS_TABLE_LEN:
            oob.append(w)
            continue
        w1 = gen_weight_f32(c, b, curve, idx, 1)
        if abs(got - w1) < WHEEL_GAIN_TOL:
            exact += 1
        else:
            div.append((w, got, w1))
    ok = exact == 79 and not div and oob == [91]
    div_summary = ", ".join(f"w{w}:{g:.4f}!={f:.4f}" for w, g, f in div)
    results.append(
        CheckResult(
            "WHEEL_GAIN vs bank0_CODE gen_weight",
            ok,
            f"{exact}/79 in-range match held=1 (<6e-5); {len(div)} diverge [{div_summary}]; "
            f"oob={oob}",
        )
    )
    # Verify WHEEL_GAIN_LEGACY preserves the previous D2026 opt-out values
    leg_exact = 0
    leg_held2 = []
    leg_interp_div = []
    leg_oob = []
    for i, got in enumerate(keys["wheel_gain_legacy"]):
        w = 12 + i
        idx = w + 12
        if idx >= WHEELS_TABLE_LEN:
            leg_oob.append(w)
            continue
        w1 = gen_weight_f32(c, b, curve, idx, 1)
        w2 = gen_weight_f32(c, b, curve, idx, 2)
        if abs(got - w1) < WHEEL_GAIN_TOL:
            leg_exact += 1
        elif abs(got - w2) < WHEEL_GAIN_TOL:
            leg_held2.append(w)
        else:
            leg_interp_div.append((w, got, w1))
    leg_ok = (
        leg_exact == 66
        and set(leg_held2) == KNOWN_HELD2_WHEELS
        and {x[0] for x in leg_interp_div} == KNOWN_INTERP_DIVERGENT_WHEELS
        and leg_oob == [91]
    )
    results.append(
        CheckResult(
            "WHEEL_GAIN_LEGACY audit vs bank0_CODE gen_weight",
            leg_ok,
            f"{leg_exact}/80 match held=1 (<6e-5); {len(leg_held2)} match held=2 {leg_held2}; "
            f"{len(leg_interp_div)} diverge; oob={leg_oob}",
        )
    )
    return results


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--pno", type=Path, default=None, help="Path to PNO/core1_sram.bin")
    ap.add_argument("--bank0", type=Path, default=None, help="Path to bank0_CODE.bin")
    args = ap.parse_args(argv)

    wheels = parse_b3_wheels((ORGAN_DIR / "b3_wheels.rs").read_text(encoding="utf-8"))
    keys = parse_b3_keys((ORGAN_DIR / "b3_keys.rs").read_text(encoding="utf-8"))
    tail_db = parse_b3_tail((ORGAN_DIR / "b3_tail.rs").read_text(encoding="utf-8"))

    results = [
        check_generator_csv(wheels, DATA_DIR / "b3-generator-gains.csv"),
        check_captured_wheels_csv(keys, DATA_DIR / "keydown-b3-wheels.csv"),
        check_key_weights_csv(keys, DATA_DIR / "b3-key-weights.csv"),
        check_tail_csv(tail_db, DATA_DIR / "b3-tail-gain.csv"),
    ]

    pno_path = args.pno if args.pno is not None else (DEFAULT_PNO if DEFAULT_PNO.exists() else None)
    if pno_path is not None:
        results.extend(check_pno_sram(wheels, pno_path.read_bytes()))
    else:
        print(f"[SKIP] PNO/core1_sram.bin checks (not found at {DEFAULT_PNO}; pass --pno)")

    bank0_path = (
        args.bank0
        if args.bank0 is not None
        else (DEFAULT_BANK0 if DEFAULT_BANK0.exists() else None)
    )
    if bank0_path is not None:
        results.extend(check_bank0_code(wheels, keys, bank0_path.read_bytes()))
    else:
        print(f"[SKIP] bank0_CODE.bin checks (not found at {DEFAULT_BANK0}; pass --bank0)")

    for r in results:
        mark = "PASS" if r.ok else "FAIL"
        print(f"[{mark}] {r.name}: {r.detail}")
    return 0 if all(r.ok for r in results) else 1


if __name__ == "__main__":
    sys.exit(main())
