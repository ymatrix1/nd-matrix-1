"""Unit tests for tools/verify_telemetry_sustain.py using synthetic ARM buffers."""

from __future__ import annotations

import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import verify_telemetry_sustain as vts  # noqa: E402


def _enc_dp_imm(op: int, rn: int, rd: int, imm8: int, rot_half: int = 0, s: int = 0) -> int:
    return (
        (0xE << 28)
        | (1 << 25)
        | (op << 21)
        | (s << 20)
        | (rn << 16)
        | (rd << 12)
        | ((rot_half & 0xF) << 8)
        | (imm8 & 0xFF)
    )


def _mov_imm(rd: int, imm8: int, rot_half: int = 0) -> int:
    return _enc_dp_imm(0xD, 0, rd, imm8, rot_half=rot_half)


def _cmp_imm(rn: int, imm8: int, rot_half: int = 0) -> int:
    return _enc_dp_imm(0xA, rn, 0, imm8, rot_half=rot_half, s=1)


def _add_imm(rn: int, rd: int, imm8: int, rot_half: int = 0) -> int:
    return _enc_dp_imm(0x4, rn, rd, imm8, rot_half=rot_half)


def _ls_imm(
    *,
    is_load: bool,
    is_byte: bool,
    rn: int,
    rd: int,
    offset: int,
    cond: int = 0xE,
) -> int:
    return (
        (cond << 28)
        | (1 << 26)
        | (1 << 24)
        | (1 << 23)
        | (int(is_byte) << 22)
        | (int(is_load) << 20)
        | (rn << 16)
        | (rd << 12)
        | (offset & 0xFFF)
    )


def _bl(from_addr: int, to_addr: int) -> int:
    delta = (to_addr - (from_addr + 8)) >> 2
    return (0xE << 28) | (0xB << 24) | (delta & 0xFFFFFF)


def _put(buf: bytearray, base: int, addr: int, val: int) -> None:
    struct.pack_into("<I", buf, addr - base, val & 0xFFFFFFFF)


def _synthetic_images() -> tuple[bytearray, bytearray]:
    code = bytearray(0x540000)
    sram = bytearray(0x2000)

    # OLED count
    _put(code, vts.CODE_BASE, 0xC024B6D8, _mov_imm(0, 2))
    _put(code, vts.CODE_BASE, 0xC024B6E0, _bl(0xC024B6E0, 0xC00770B4))

    # OLED bytes and page layout
    _put(code, vts.CODE_BASE, 0xC0076944, _mov_imm(1, 0xB0))
    _put(code, vts.CODE_BASE, 0xC0076968, _mov_imm(1, 0x10))
    _put(
        code,
        vts.CODE_BASE,
        0xC0076988,
        _ls_imm(is_load=True, is_byte=False, rn=4, rd=1, offset=0x18),
    )
    # 1024 = 0x400 = ROR(1, 22) -> rot_half = 11
    _put(code, vts.CODE_BASE, 0xC007698C, _mov_imm(2, 1, rot_half=11))
    _put(code, vts.CODE_BASE, 0xC007746C, _mov_imm(0, 64))
    # add r3, r3, r2, lsl #7
    _put(
        code,
        vts.CODE_BASE,
        0xC0040708,
        (0xE << 28) | (0x4 << 21) | (3 << 16) | (3 << 12) | (7 << 7) | 2,
    )

    # LED scan (SRAM)
    # 0x100 = ROR(1, 24) -> rot_half = 12
    _put(sram, vts.SRAM_BASE, 0x80001634, _cmp_imm(3, 1, rot_half=12))
    # 0x60000000 = ROR(6, 4) -> rot_half = 2
    _put(sram, vts.SRAM_BASE, 0x80001654, _mov_imm(1, 6, rot_half=2))
    _put(
        sram,
        vts.SRAM_BASE,
        0x80001660,
        _ls_imm(is_load=False, is_byte=False, rn=1, rd=5, offset=0x10),
    )
    _put(
        sram,
        vts.SRAM_BASE,
        0x80001678,
        _ls_imm(is_load=False, is_byte=True, rn=1, rd=5, offset=0x14),
    )
    _put(
        sram,
        vts.SRAM_BASE,
        0x80001690,
        _ls_imm(is_load=False, is_byte=False, rn=1, rd=5, offset=0x20),
    )
    _put(
        sram,
        vts.SRAM_BASE,
        0x800016B4,
        _ls_imm(is_load=False, is_byte=True, rn=1, rd=5, offset=0x24),
    )
    _put(
        sram,
        vts.SRAM_BASE,
        0x800016B8,
        _ls_imm(is_load=False, is_byte=True, rn=1, rd=4, offset=0x16),
    )
    for i, ptr in enumerate((0x8000C0C0, 0x8000C0E0, 0x8000C100, 0x8000C120)):
        code_ptr_addr = 0xC053E0AC + i * 4
        _put(sram, vts.SRAM_BASE, 0x80001704 + i * 4, code_ptr_addr)
        _put(code, vts.CODE_BASE, code_ptr_addr, ptr)

    # Sostenuto guards
    _put(code, vts.CODE_BASE, 0xC00C740C, _cmp_imm(6, 0x22))
    _put(code, vts.CODE_BASE, 0xC00C7420, _cmp_imm(3, 1))
    _put(code, vts.CODE_BASE, 0xC00C7428, _cmp_imm(3, 0))
    _put(
        code,
        vts.CODE_BASE,
        0xC00C7430,
        _ls_imm(is_load=True, is_byte=False, rn=0, rd=3, offset=0xA48),
    )
    _put(code, vts.CODE_BASE, 0xC00C7434, _cmp_imm(3, 0))
    _put(
        code,
        vts.CODE_BASE,
        0xC00C7570,
        _ls_imm(is_load=False, is_byte=False, rn=4, rd=3, offset=0xA48),
    )
    _put(
        code,
        vts.CODE_BASE,
        0xC00C75F8,
        _ls_imm(is_load=True, is_byte=False, rn=0, rd=3, offset=0xA48),
    )
    _put(code, vts.CODE_BASE, 0xC00C75FC, _cmp_imm(3, 1))
    _put(code, vts.CODE_BASE, 0xC00C7604, _add_imm(0, 3, 0x38))
    # 0x238 = ROR(0x8E, 30) -> rot_half = 15
    _put(code, vts.CODE_BASE, 0xC00C7608, _add_imm(0, 1, 0x8E, rot_half=15))
    _put(
        code,
        vts.CODE_BASE,
        0xC00C7624,
        _ls_imm(is_load=True, is_byte=False, rn=4, rd=3, offset=0x840),
    )
    _put(code, vts.CODE_BASE, 0xC00C7628, _cmp_imm(3, 1))
    _put(
        code,
        vts.CODE_BASE,
        0xC00C762C,
        _ls_imm(is_load=False, is_byte=False, rn=4, rd=3, offset=0xA4C, cond=0xC),
    )
    _put(code, vts.CODE_BASE, 0xC00C7630, _mov_imm(3, 1))
    _put(
        code,
        vts.CODE_BASE,
        0xC00C7634,
        _ls_imm(is_load=False, is_byte=False, rn=4, rd=3, offset=0xA48),
    )

    return code, sram


def test_all_checks_pass_on_synthetic_match() -> None:
    code, sram = _synthetic_images()
    for name, ok, detail in vts.run_all(bytes(code), bytes(sram)):
        assert ok, f"{name} failed unexpectedly: {detail}"


def test_checks_detect_mismatch() -> None:
    code, sram = _synthetic_images()
    _put(code, vts.CODE_BASE, 0xC024B6D8, _mov_imm(0, 3))
    ok, _ = vts.verify_oled_count(bytes(code))
    assert not ok

    _put(code, vts.CODE_BASE, 0xC007698C, _mov_imm(2, 2, rot_half=11))
    ok, _ = vts.verify_oled_bytes_and_layout(bytes(code))
    assert not ok

    _put(sram, vts.SRAM_BASE, 0x80001634, _cmp_imm(3, 2, rot_half=12))
    ok, _ = vts.verify_led_positions(bytes(code), bytes(sram))
    assert not ok

    _put(code, vts.CODE_BASE, 0xC00C75FC, _cmp_imm(3, 0))
    ok, _ = vts.verify_sostenuto_guards(bytes(code))
    assert not ok


def test_main_skips_when_images_missing(tmp_path: Path, capsys) -> None:
    rc = vts.main(
        ["--code", str(tmp_path / "missing_code"), "--sram", str(tmp_path / "missing_sram")]
    )
    assert rc == 0
    assert "SKIP" in capsys.readouterr().out
