"""Tests for `tools/verify_piano_pedal_clock_sync.py` using synthetic images and repo `.rs`."""

from __future__ import annotations

import struct
from pathlib import Path

import pytest
import verify_piano_pedal_clock_sync as mod


def _encode_branch(addr: int, target: int, op: int) -> int:
    imm = ((target - addr - 8) >> 2) & 0x00FFFFFF
    return op | imm


def _synthetic_code(
    *,
    soft: int = 1,
    restart: int = 2,
    beat_imm12: int = 0x702,  # 0x80000 in ARM rotated imm12 (rot=7 -> ror(2, 14))
) -> bytes:
    """Build a synthetic `bank0_CODE.bin` buffer matching the parsed Rust constants."""
    buf = bytearray(0x540000)
    base = mod.ARM_BASE

    # Populate zone 1 (c, d) = (0x13, 0x00).
    cd_off = mod.ZONE1_CD_ADDR - base
    buf[cd_off] = 0x13
    buf[cd_off + 1] = 0x00

    # Build a synthetic r8/curve11 matching real X_SWEEP and exact values at v=30, 60, 90.
    x_sweep = mod.parse_x_sweep(mod.DEFAULT_VELOCITY_RS)
    exact_unswept = {30: 116, 60: 71, 90: 34}
    for v in range(1, 128):
        r8_off = mod.R8_TABLE_ADDR + 2 * (v + 128 * mod.R8_CURVE_SEL) - base
        struct.pack_into("<h", buf, r8_off, v)
        x = exact_unswept.get(v, mod.interpolate_half_up(x_sweep, v))
        # Find smallest T in 0..=255 such that ((128 - 0x13) * T) >> 7 == x.
        t = next((cand for cand in range(256) if ((109 * cand) >> 7) == x), 0)
        buf[mod.CURVE11_ADDR + v - base] = t

    # KEY_DOWN trampoline -> handler -> SOFT branch.
    handler = 0xC0243F54
    soft_tgt = 0xC0244090
    exit_tgt = 0xC0243F7C
    kd_off = mod.KEY_DOWN_ADDR - base
    struct.pack_into(
        "<2I",
        buf,
        kd_off,
        mod._SUB_R0_R0_D0,
        _encode_branch(mod.KEY_DOWN_ADDR + 4, handler, mod._B_OP),
    )

    h_off = handler - base
    struct.pack_into(
        "<4I",
        buf,
        h_off + 0x34,
        mod._CMP_R3_IMM_OP | soft,
        _encode_branch(handler + 0x38, soft_tgt, mod._BEQ_OP),
        mod._CMP_R3_IMM_OP | restart,
        _encode_branch(handler + 0x40, exit_tgt, mod._BNE_OP),
    )

    s_off = soft_tgt - base
    struct.pack_into(
        "<4I",
        buf,
        s_off + 0x10,
        0xE3510000 | beat_imm12,  # cmp r1, #BEAT_WORD
        _encode_branch(soft_tgt + 0x14, exit_tgt, mod._BLO_OP),
        0xE3530000 | beat_imm12,  # cmp r3, #BEAT_WORD
        _encode_branch(soft_tgt + 0x1C, exit_tgt, mod._BLO_OP),
    )
    return bytes(buf)


def test_parsers_read_real_rust_sources() -> None:
    x_sweep = mod.parse_x_sweep(mod.DEFAULT_VELOCITY_RS)
    assert len(x_sweep) == 79
    assert x_sweep[0] == (1, 170)
    assert x_sweep[-1] == (127, 0)

    shift, residuals, measured = mod.parse_soft_pedal(mod.DEFAULT_SOFT_PEDAL_RS)
    assert shift == 15
    assert len(residuals) == 6
    assert len(measured) == 7

    clk = mod.parse_clock_sync(mod.DEFAULT_CLOCK_SYNC_RS)
    assert clk == mod.ClockSyncConstants(soft=1, restart=2, beat_word=0x80000)


def test_verify_all_passes_on_synthetic_image() -> None:
    summary, errors = mod.verify_all(
        _synthetic_code(),
        mod.DEFAULT_VELOCITY_RS,
        mod.DEFAULT_SOFT_PEDAL_RS,
        mod.DEFAULT_CLOCK_SYNC_RS,
    )
    assert errors == []
    assert len(summary) == 3
    assert "79/79 exact" in summary[0]
    assert "6/6 satisfy" in summary[1]


def test_negative_mutation_detects_x_sweep_mismatch(tmp_path: Path) -> None:
    mutated = tmp_path / "velocity_level.rs"
    text = mod.DEFAULT_VELOCITY_RS.read_text(encoding="utf-8").replace("(1, 170)", "(1, 171)", 1)
    mutated.write_text(text, encoding="utf-8")
    _, errors = mod.verify_all(
        _synthetic_code(), mutated, mod.DEFAULT_SOFT_PEDAL_RS, mod.DEFAULT_CLOCK_SYNC_RS
    )
    assert any("X_SWEEP mismatch" in e for e in errors)


def test_negative_mutation_detects_residual_steps_mismatch(tmp_path: Path) -> None:
    mutated = tmp_path / "soft_pedal.rs"
    text = mod.DEFAULT_SOFT_PEDAL_RS.read_text(encoding="utf-8").replace(
        "(90, 4.0)", "(90, 5.0)", 1
    )
    mutated.write_text(text, encoding="utf-8")
    _, errors = mod.verify_all(
        _synthetic_code(), mod.DEFAULT_VELOCITY_RS, mutated, mod.DEFAULT_CLOCK_SYNC_RS
    )
    assert any("RESIDUAL_STEPS" in e for e in errors)


def test_negative_mutation_detects_clock_sync_mismatch(tmp_path: Path) -> None:
    mutated = tmp_path / "clock_sync.rs"
    text = mod.DEFAULT_CLOCK_SYNC_RS.read_text(encoding="utf-8").replace("0x8_0000", "0x4_0000", 1)
    mutated.write_text(text, encoding="utf-8")
    _, errors = mod.verify_all(
        _synthetic_code(), mod.DEFAULT_VELOCITY_RS, mod.DEFAULT_SOFT_PEDAL_RS, mutated
    )
    assert any("clock_sync.rs mismatch" in e for e in errors)


def test_missing_explicit_code_path_fails(tmp_path: Path) -> None:
    assert mod.main([str(tmp_path / "does_not_exist.bin")]) == 2


def test_missing_default_code_skips_cleanly(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    monkeypatch.setattr(mod, "DEFAULT_CODE", tmp_path / "missing.bin")
    assert mod.main([]) == 0
