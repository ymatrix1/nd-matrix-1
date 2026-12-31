#!/usr/bin/env python3
"""Verify piano pedal, velocity-level, and clock-sync constants against `bank0_CODE.bin`.

Parses constants directly from:
  - `crates/nord-core/src/piano/velocity_level.rs` (`X_SWEEP`)
  - `crates/nord-core/src/piano/soft_pedal.rs` (`VELOCITY_SHIFT`, `RESIDUAL_STEPS`, `MEASURED`)
  - `crates/nord-core/src/engine/clock_sync.rs` (`SOFT`, `RESTART`, `BEAT_WORD`)

Checks against an unpacked OS v1.66 `bank0_CODE.bin` (zero firmware bytes or disassembly
stored here; D20, D128):
  1. `X_SWEEP` (79 entries) matches the firmware velocity curve (`r8` table, `curve11`, zone 1
     `(c, d)`), and measures the interpolation error of `x_at` at the 48 unswept velocities.
  2. `RESIDUAL_STEPS` (6 measured velocities 45..=120) satisfies the exact identity
     `2 * (X(v - VELOCITY_SHIFT) - X(v)) + steps == 40` against firmware `X(v)`, and agrees
     with `-60 * log2(soft(v) / plain(v - 15))` from `MEASURED`.
  3. `SOFT`, `RESTART`, and `BEAT_WORD` match the ARM compare immediates in the Master Clock
     keyboard-sync routine reached from `KEY_DOWN` (`0xC023CB40`).

Usage:
    uv run python tools/verify_piano_pedal_clock_sync.py [path/to/bank0_CODE.bin]
"""

from __future__ import annotations

import argparse
import math
import re
import struct
import sys
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_CODE = ROOT / "target" / "fw_unpacked" / "bank0_CODE.bin"
DEFAULT_VELOCITY_RS = ROOT / "crates" / "nord-core" / "src" / "piano" / "velocity_level.rs"
DEFAULT_SOFT_PEDAL_RS = ROOT / "crates" / "nord-core" / "src" / "piano" / "soft_pedal.rs"
DEFAULT_CLOCK_SYNC_RS = ROOT / "crates" / "nord-core" / "src" / "engine" / "clock_sync.rs"

ARM_BASE = 0xC0000000
R8_TABLE_ADDR = 0xC02B3128 + 0x18
R8_CURVE_SEL = 6
CURVE11_ADDR = 0xC0532664 + 11 * 1024
ZONE1_CD_ADDR = 0xC02A1208 + 0xB80 + 2 * 1
KEY_DOWN_ADDR = 0xC023CB40
SOFT_PEDAL_TOTAL_STEPS = 40

# ARM instruction masks (no disassembly bytes stored).
_B_MASK = 0xFF000000
_B_OP = 0xEA000000
_BEQ_OP = 0x0A000000
_BNE_OP = 0x1A000000
_BLO_OP = 0x3A000000
_SUB_R0_R0_D0 = 0xE24000D0
_CMP_R3_IMM_MASK = 0xFFFFF000
_CMP_R3_IMM_OP = 0xE3530000
_CMP_IMM_MASK = 0xFFF0F000
_CMP_IMM_OP = 0xE3500000
_SUB_MASK = 0xFFE00FFF


@dataclass(frozen=True)
class ClockSyncConstants:
    soft: int
    restart: int
    beat_word: int


def _decode_branch(addr: int, word: int, op: int) -> int | None:
    if (word & _B_MASK) != op:
        return None
    imm = word & 0x00FFFFFF
    if imm & 0x00800000:
        imm -= 0x01000000
    return (addr + 8 + (imm << 2)) & 0xFFFFFFFF


def _decode_arm_imm12(imm12: int) -> int:
    rot = ((imm12 >> 8) & 0xF) * 2
    val = imm12 & 0xFF
    return ((val >> rot) | (val << (32 - rot))) & 0xFFFFFFFF if rot else val


def parse_x_sweep(rs_path: Path) -> list[tuple[int, int]]:
    """Parse `pub const X_SWEEP: [(u8, i16); N] = [...];` from `velocity_level.rs`."""
    text = rs_path.read_text(encoding="utf-8")
    m = re.search(r"pub const X_SWEEP:\s*\[\(u8,\s*i16\);\s*(\d+)\]\s*=\s*\[(.*?)\];", text, re.S)
    if not m:
        raise ValueError(f"X_SWEEP not found in {rs_path}")
    expected_len = int(m.group(1))
    pairs = [(int(v), int(x)) for v, x in re.findall(r"\(\s*(\d+)\s*,\s*(-?\d+)\s*\)", m.group(2))]
    if len(pairs) != expected_len:
        raise ValueError(f"X_SWEEP length mismatch: parsed {len(pairs)}, declared {expected_len}")
    return pairs


def parse_soft_pedal(
    rs_path: Path,
) -> tuple[int, list[tuple[int, float]], list[tuple[int, float, float]]]:
    """Parse `VELOCITY_SHIFT`, `RESIDUAL_STEPS`, and `MEASURED` from `soft_pedal.rs`."""
    text = rs_path.read_text(encoding="utf-8")
    m_shift = re.search(r"pub const VELOCITY_SHIFT:\s*u8\s*=\s*(\d+);", text)
    if not m_shift:
        raise ValueError(f"VELOCITY_SHIFT not found in {rs_path}")
    shift = int(m_shift.group(1))

    m_res = re.search(
        r"pub const RESIDUAL_STEPS:\s*\[\(u8,\s*f32\);\s*(\d+)\]\s*=\s*\[(.*?)\];", text, re.S
    )
    if not m_res:
        raise ValueError(f"RESIDUAL_STEPS not found in {rs_path}")
    res_len = int(m_res.group(1))
    residuals = [
        (int(v), float(s))
        for v, s in re.findall(r"\(\s*(\d+)\s*,\s*(-?\d+(?:\.\d+)?)\s*\)", m_res.group(2))
    ]
    if len(residuals) != res_len:
        raise ValueError(f"RESIDUAL_STEPS length mismatch: {len(residuals)} vs {res_len}")

    m_meas = re.search(
        r"const MEASURED:\s*\[\(u8,\s*f32,\s*f32\);\s*(\d+)\]\s*=\s*\[(.*?)\];", text, re.S
    )
    if not m_meas:
        raise ValueError(f"MEASURED not found in {rs_path}")
    meas_len = int(m_meas.group(1))
    measured = [
        (int(v), float(p), float(s))
        for v, p, s in re.findall(
            r"\(\s*(\d+)\s*,\s*(-?\d+(?:\.\d+)?)\s*,\s*(-?\d+(?:\.\d+)?)\s*\)", m_meas.group(2)
        )
    ]
    if len(measured) != meas_len:
        raise ValueError(f"MEASURED length mismatch: {len(measured)} vs {meas_len}")
    return shift, residuals, measured


def parse_clock_sync(rs_path: Path) -> ClockSyncConstants:
    """Parse `SOFT`, `RESTART`, and `BEAT_WORD` from `clock_sync.rs`."""
    text = rs_path.read_text(encoding="utf-8")
    m_soft = re.search(r"const SOFT:\s*u8\s*=\s*(\w+);", text)
    m_restart = re.search(r"const RESTART:\s*u8\s*=\s*(\w+);", text)
    m_beat = re.search(r"const BEAT_WORD:\s*u32\s*=\s*(0x[0-9A-Fa-f_]+|\d+);", text)
    if not (m_soft and m_restart and m_beat):
        raise ValueError(f"SOFT/RESTART/BEAT_WORD not found in {rs_path}")
    return ClockSyncConstants(
        soft=int(m_soft.group(1), 0),
        restart=int(m_restart.group(1), 0),
        beat_word=int(m_beat.group(1).replace("_", ""), 0),
    )


def extract_firmware_x(code: bytes) -> dict[int, int]:
    """Compute `X(v)` for `v` in `1..=127` from the OS v1.66 velocity curve tables."""
    cd_off = ZONE1_CD_ADDR - ARM_BASE
    if cd_off < 0 or cd_off + 2 > len(code):
        raise ValueError("zone 1 (c, d) offset out of bounds")
    c, d = code[cd_off], code[cd_off + 1]
    out: dict[int, int] = {}
    for v in range(1, 128):
        r8_off = R8_TABLE_ADDR + 2 * (v + 128 * R8_CURVE_SEL) - ARM_BASE
        if r8_off < 0 or r8_off + 2 > len(code):
            raise ValueError(f"r8 table offset out of bounds for velocity {v}")
        r8 = struct.unpack_from("<h", code, r8_off)[0]
        t_off = CURVE11_ADDR + r8 - ARM_BASE
        if t_off < 0 or t_off >= len(code):
            raise ValueError(f"curve11 offset out of bounds for r8={r8}")
        t = code[t_off]
        out[v] = max(0, min(249, d + (((128 - c) * t) >> 7)))
    return out


def interpolate_half_up(points: list[tuple[int, int]], at: int) -> int:
    """Match `interpolate` in `velocity_level.rs` (linear, rounded half up, clamped)."""
    if at <= points[0][0]:
        return points[0][1]
    if at >= points[-1][0]:
        return points[-1][1]
    for i in range(1, len(points)):
        if at <= points[i][0]:
            lo, hi = points[i - 1], points[i]
            span = hi[0] - lo[0]
            along = at - lo[0]
            s = lo[1] * span + (hi[1] - lo[1]) * along
            return (2 * s + span) // (2 * span)
    return points[-1][1]


def extract_clock_sync_immediates(code: bytes) -> ClockSyncConstants:
    """Decode `SOFT`, `RESTART`, and `BEAT_WORD` from `KEY_DOWN` (`0xC023CB40`)."""
    kd_off = KEY_DOWN_ADDR - ARM_BASE
    if kd_off < 0 or kd_off + 8 > len(code):
        raise ValueError("KEY_DOWN address out of bounds")
    sub_w, b_w = struct.unpack_from("<2I", code, kd_off)
    if sub_w != _SUB_R0_R0_D0:
        raise ValueError(f"unexpected instruction at KEY_DOWN: {sub_w:#010x}")
    handler = _decode_branch(KEY_DOWN_ADDR + 4, b_w, _B_OP)
    if handler is None:
        raise ValueError(f"KEY_DOWN missing branch: {b_w:#010x}")

    h_off = handler - ARM_BASE
    if h_off < 0 or h_off + 0x60 > len(code):
        raise ValueError(f"clock sync handler {handler:#x} out of bounds")

    soft = restart = soft_target = None
    for off in range(h_off, h_off + 0x58, 4):
        w0, w1, w2, w3 = struct.unpack_from("<4I", code, off)
        if (w0 & _CMP_R3_IMM_MASK) == _CMP_R3_IMM_OP and (w2 & _CMP_R3_IMM_MASK) == _CMP_R3_IMM_OP:
            tgt = _decode_branch(ARM_BASE + off + 4, w1, _BEQ_OP)
            if tgt is not None and (w3 & _B_MASK) == _BNE_OP:
                soft = _decode_arm_imm12(w0 & 0xFFF)
                restart = _decode_arm_imm12(w2 & 0xFFF)
                soft_target = tgt
                break
    if soft is None or restart is None or soft_target is None:
        raise ValueError(f"SOFT/RESTART compare pair not found in {handler:#x}")

    s_off = soft_target - ARM_BASE
    if s_off < 0 or s_off + 0x30 > len(code):
        raise ValueError(f"SOFT branch {soft_target:#x} out of bounds")

    beat_imms: list[int] = []
    for off in range(s_off, s_off + 0x24, 4):
        w = struct.unpack_from("<I", code, off)[0]
        if (w & _CMP_IMM_MASK) == _CMP_IMM_OP:
            nxt = struct.unpack_from("<I", code, off + 4)[0]
            if (nxt & _B_MASK) == _BLO_OP:
                beat_imms.append(_decode_arm_imm12(w & 0xFFF))
    if len(beat_imms) != 2 or beat_imms[0] != beat_imms[1]:
        raise ValueError(f"expected two matching BEAT_WORD compares, got {beat_imms}")
    return ClockSyncConstants(soft=soft, restart=restart, beat_word=beat_imms[0])


def verify_all(
    code: bytes,
    velocity_rs: Path,
    soft_pedal_rs: Path,
    clock_sync_rs: Path,
) -> tuple[list[str], list[str]]:
    """Run all three checks; return `(summary_lines, errors)`."""
    summary: list[str] = []
    errors: list[str] = []

    fw_x = extract_firmware_x(code)
    x_sweep = parse_x_sweep(velocity_rs)
    x_bad = [(v, x, fw_x[v]) for v, x in x_sweep if x != fw_x[v]]
    if x_bad:
        errors.append(f"X_SWEEP mismatch ({len(x_bad)}): {x_bad[:5]}")
    sweep_vs = {v for v, _ in x_sweep}
    interp_errs = [
        (v, interpolate_half_up(x_sweep, v), fw_x[v]) for v in range(1, 128) if v not in sweep_vs
    ]
    nonzero_interp = [e for e in interp_errs if e[1] != e[2]]
    max_interp_err = max((abs(a - b) for _, a, b in interp_errs), default=0)
    summary.append(
        f"velocity_level.rs X_SWEEP: {len(x_sweep) - len(x_bad)}/{len(x_sweep)} exact; "
        f"unswept interp: {len(nonzero_interp)}/{len(interp_errs)} differ, "
        f"max_err={max_interp_err} X step(s)"
    )

    shift, residuals, measured = parse_soft_pedal(soft_pedal_rs)
    res_bad = []
    for v, steps in residuals:
        total = 2 * (fw_x[v - shift] - fw_x[v]) + steps
        if total != SOFT_PEDAL_TOTAL_STEPS:
            res_bad.append((v, total))
    if res_bad:
        errors.append(f"RESIDUAL_STEPS identity != {SOFT_PEDAL_TOTAL_STEPS}: {res_bad}")
    meas_by_v = {v: (p, s) for v, p, s in measured}
    meas_errs = []
    for v, steps in residuals:
        if v - shift in meas_by_v and v in meas_by_v:
            raw = -60.0 * math.log2(meas_by_v[v][1] / meas_by_v[v - shift][0])
            meas_errs.append(abs(steps - raw))
    max_meas_err = max(meas_errs, default=0.0)
    if max_meas_err >= 0.1:
        errors.append(f"RESIDUAL_STEPS vs MEASURED max error {max_meas_err:.4f} >= 0.1")
    summary.append(
        f"soft_pedal.rs RESIDUAL_STEPS: "
        f"{len(residuals) - len(res_bad)}/{len(residuals)} satisfy "
        f"2*(X(v-{shift})-X(v))+steps=={SOFT_PEDAL_TOTAL_STEPS}; "
        f"max_rounding_err={max_meas_err:.4f} steps"
    )

    rs_clk = parse_clock_sync(clock_sync_rs)
    fw_clk = extract_clock_sync_immediates(code)
    if rs_clk != fw_clk:
        errors.append(f"clock_sync.rs mismatch: rust={rs_clk} vs firmware={fw_clk}")
    summary.append(
        f"clock_sync.rs: SOFT={fw_clk.soft} (rust {rs_clk.soft}), "
        f"RESTART={fw_clk.restart} (rust {rs_clk.restart}), "
        f"BEAT_WORD={fw_clk.beat_word:#x} (rust {rs_clk.beat_word:#x})"
    )
    return summary, errors


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("code", nargs="?", type=Path, help="unpacked bank0_CODE.bin")
    ap.add_argument("--velocity-rs", type=Path, default=DEFAULT_VELOCITY_RS)
    ap.add_argument("--soft-pedal-rs", type=Path, default=DEFAULT_SOFT_PEDAL_RS)
    ap.add_argument("--clock-sync-rs", type=Path, default=DEFAULT_CLOCK_SYNC_RS)
    ns = ap.parse_args(argv)

    explicit = ns.code is not None
    code_path = ns.code if explicit else DEFAULT_CODE
    if not code_path.is_file():
        if explicit:
            print(f"ERROR: firmware image not found: {code_path}", file=sys.stderr)
            return 2
        print(f"SKIP: {code_path} not present")
        return 0

    summary, errors = verify_all(
        code_path.read_bytes(), ns.velocity_rs, ns.soft_pedal_rs, ns.clock_sync_rs
    )
    for line in summary:
        print(line)
    for err in errors:
        print(f"FAIL: {err}", file=sys.stderr)
    return 1 if errors else 0


if __name__ == "__main__":
    raise SystemExit(main())
