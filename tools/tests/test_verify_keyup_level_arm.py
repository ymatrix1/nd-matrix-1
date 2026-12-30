"""Unit tests for tools/verify_keyup_level_arm.py using synthetic ARM32 words."""

from __future__ import annotations

import struct
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import verify_keyup_level_arm as mod


def _dp_imm(cond: int, opcode: int, rn: int, rd: int, imm8: int, rot: int = 0) -> int:
    s_bit = 1 if opcode == mod.OP_CMP else 0
    return (
        (cond << 28)
        | (0b001 << 25)
        | (opcode << 21)
        | (s_bit << 20)
        | (rn << 16)
        | (rd << 12)
        | ((rot & 0xF) << 8)
        | (imm8 & 0xFF)
    )


def _dp_reg(
    cond: int, opcode: int, rn: int, rd: int, rm: int, shift_imm: int = 0, shift_type: int = 0
) -> int:
    s_bit = 1 if opcode == mod.OP_CMP else 0
    return (
        (cond << 28)
        | (opcode << 21)
        | (s_bit << 20)
        | (rn << 16)
        | (rd << 12)
        | ((shift_imm & 0x1F) << 7)
        | ((shift_type & 0x3) << 5)
        | (rm & 0xF)
    )


def _branch(cond: int, src: int, dst: int) -> int:
    offset = ((dst - (src + 8)) >> 2) & 0xFFFFFF
    return (cond << 28) | (0b1010 << 24) | offset


def _synthetic_image(lower_inv: int = 0x5F, upper_inv: int = 0) -> bytearray:
    # Small window starting at BASE_ADDR covering up to 0xC003AA00.
    buf = bytearray(0x3AA00)

    def put(addr: int, word: int) -> None:
        struct.pack_into("<I", buf, addr - mod.BASE_ADDR, word)

    put(mod.ADDR_INIT_SENTINEL, _dp_imm(mod.COND_AL, mod.OP_MOV, 0, 9, 0xFA, rot=15))  # 1000
    put(mod.ADDR_INIT_UPPER, _dp_imm(mod.COND_AL, mod.OP_MVN, 0, 11, upper_inv))
    put(mod.ADDR_CMP_BEST, _dp_reg(mod.COND_AL, mod.OP_CMP, 9, 0, 2))
    put(mod.ADDR_BLE_SKIP, _branch(mod.COND_LE, mod.ADDR_BLE_SKIP, 0xC003A97C))
    put(mod.ADDR_MOV_BEST, _dp_reg(mod.COND_AL, mod.OP_MOV, 0, 9, 2))
    put(mod.ADDR_SUB_OFFSET, _dp_imm(mod.COND_AL, mod.OP_SUB, 1, 2, 0x64))
    put(mod.ADDR_CMP_UPPER, _dp_reg(mod.COND_AL, mod.OP_CMP, 2, 0, 11))
    put(mod.ADDR_MOVGE_UPPER, _dp_reg(mod.COND_GE, mod.OP_MOV, 0, 2, 11))
    put(mod.ADDR_CMP_FLAG, _dp_imm(mod.COND_AL, mod.OP_CMP, 12, 0, 0))
    put(mod.ADDR_BNE_TABLE, _branch(mod.COND_NE, mod.ADDR_BNE_TABLE, 0xC003A934))
    put(mod.ADDR_INIT_LOWER, _dp_imm(mod.COND_AL, mod.OP_MVN, 0, 1, lower_inv))
    put(mod.ADDR_CMP_LOWER, _dp_reg(mod.COND_AL, mod.OP_CMP, 2, 0, 1))
    put(mod.ADDR_MOVLT_LOWER, _dp_reg(mod.COND_LT, mod.OP_MOV, 0, 2, 1))
    put(mod.ADDR_SCALE_1, _dp_reg(mod.COND_AL, mod.OP_RSB, 2, 1, 2, shift_imm=30))
    put(mod.ADDR_SCALE_2, _dp_reg(mod.COND_AL, mod.OP_RSB, 2, 2, 1, shift_imm=2))
    put(mod.ADDR_LDR_FOUND, (0xE59 << 20) | (13 << 16) | (3 << 12) | 0x14)
    put(mod.ADDR_CMP_FOUND, _dp_imm(mod.COND_AL, mod.OP_CMP, 3, 0, 0))
    put(mod.ADDR_BEQ_RETURN, _branch(mod.COND_EQ, mod.ADDR_BEQ_RETURN, 0xC003AA74))
    return buf


def test_verify_image_accepts_expected_clamp_and_scale() -> None:
    facts = mod.verify_image(bytes(_synthetic_image()))
    assert facts.sentinel_x == 1000
    assert facts.raw_offset == 100
    assert (facts.lower_db_byte, facts.upper_db_byte) == (-96, -1)
    assert facts.scale_mul == -5
    assert facts.scale_range == (5, 480)
    assert facts.no_voice_returns is True


def test_verify_image_reports_changed_clamp_bounds() -> None:
    facts = mod.verify_image(bytes(_synthetic_image(lower_inv=0x3F, upper_inv=1)))
    assert (facts.lower_db_byte, facts.upper_db_byte) == (-64, -2)
    assert facts.scale_range == (10, 320)


def test_verify_image_rejects_corrupted_scale() -> None:
    buf = _synthetic_image()
    struct.pack_into(
        "<I",
        buf,
        mod.ADDR_SCALE_2 - mod.BASE_ADDR,
        _dp_reg(mod.COND_AL, mod.OP_RSB, 2, 2, 1, shift_imm=3),
    )
    with pytest.raises(ValueError, match="scale"):
        mod.verify_image(bytes(buf))


def test_main_fails_when_a_value_differs(tmp_path: Path) -> None:
    good = tmp_path / "good.bin"
    good.write_bytes(bytes(_synthetic_image()))
    assert mod.main([str(good)]) == 0
    bad = tmp_path / "bad.bin"
    bad.write_bytes(bytes(_synthetic_image(lower_inv=0x5E)))
    assert mod.main([str(bad)]) == 1
