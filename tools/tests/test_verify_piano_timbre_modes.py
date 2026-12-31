"""Tests for `tools/verify_piano_timbre_modes.py` using synthetic in-memory images."""

from __future__ import annotations

import struct
from pathlib import Path

import pytest
import verify_piano_timbre_modes as mod


def _encode_bl(addr: int, target: int) -> int:
    imm = ((target - addr - 8) >> 2) & 0x00FFFFFF
    return 0xEB000000 | imm


def _synthetic_code(modes: tuple[int, ...] = mod.CLAV_MODES, *, guard: bool = True) -> bytes:
    """Build a minimal synthetic ARM buffer matching the jump-table layout."""
    buf = bytearray(0x200)
    base = mod.ARM_BASE
    dispatch_off = 0x40
    callee_addr = base + 0x180

    if guard:
        struct.pack_into("<I", buf, dispatch_off - 12, mod._CMP_R5_1)
    for i, w in enumerate(mod._DISPATCH_WORDS):
        struct.pack_into("<I", buf, dispatch_off + 4 * i, w)
    # Fallback branch placeholder after ldrls pc, ...
    struct.pack_into("<I", buf, dispatch_off + 4 * len(mod._DISPATCH_WORDS), 0xEA000000)
    table_off = dispatch_off + 4 * (len(mod._DISPATCH_WORDS) + 1)

    for keq, mode in enumerate(modes):
        tgt_off = 0x90 + 16 * keq
        tgt_addr = base + tgt_off
        struct.pack_into("<I", buf, table_off + 4 * keq, tgt_addr)
        struct.pack_into("<I", buf, tgt_off, 0xE5940094)  # ldr r0, [r4, #0x94]
        struct.pack_into("<I", buf, tgt_off + 4, 0xE3A01000 | mode)  # mov r1, #mode
        struct.pack_into("<I", buf, tgt_off + 8, _encode_bl(tgt_addr + 8, callee_addr))
    return bytes(buf)


def test_extracts_clav_modes_from_synthetic_image() -> None:
    table = mod.extract_clav_modes(_synthetic_code())
    assert table.modes == mod.CLAV_MODES
    assert table.family_guard_ok is True
    assert table.callee_addr == mod.ARM_BASE + 0x180


def test_detects_missing_dispatch_pattern() -> None:
    with pytest.raises(ValueError, match="not found"):
        mod.extract_clav_modes(bytes(0x100))


def test_detects_missing_family_guard() -> None:
    table = mod.extract_clav_modes(_synthetic_code(guard=False))
    assert table.family_guard_ok is False


def test_detects_mismatched_mode_via_main(tmp_path: Path) -> None:
    mutated = (*mod.CLAV_MODES[:-1], 0x0D)
    code_path = tmp_path / "bank0_CODE.bin"
    code_path.write_bytes(_synthetic_code(modes=mutated))
    assert mod.main([str(code_path), "--rust-src", str(mod.DEFAULT_RUST_SRC)]) == 1


def test_matches_rust_src_via_main(tmp_path: Path) -> None:
    code_path = tmp_path / "bank0_CODE.bin"
    code_path.write_bytes(_synthetic_code())
    assert mod.main([str(code_path), "--rust-src", str(mod.DEFAULT_RUST_SRC)]) == 0


def test_parse_rust_clav_modes_matches_constant() -> None:
    assert mod.parse_rust_clav_modes(mod.DEFAULT_RUST_SRC) == mod.CLAV_MODES
