"""Unit tests for tools/verify_arm_lle_w19_provenance.py using synthetic fixtures."""

from __future__ import annotations

import struct
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import verify_arm_lle_w19_provenance as v  # noqa: E402


def _make_timer0_image(irq_tim34: int = 22) -> bytes:
    """Build a minimal synthetic ARM image with the Timer0 TIM34 constructor pattern."""
    # Place constructor at offset 0x100, literal pool at offset 0x120
    words = [0] * 0x100
    # off 0x100 - 0x10 = 0xF0: CMP r1, #1
    words[0xF0 // 4] = 0xE351_0001
    # off 0x100: LDR r3, [pc, #0x18] -> pc = 0x108, ea = 0x120
    words[0x100 // 4] = 0xE59F_3018
    # off 0x108: MOVNE r2, #21
    words[0x108 // 4] = 0x13A0_2015
    # off 0x10C: MOVEQ r2, #irq_tim34
    words[0x10C // 4] = 0x03A0_2000 | (irq_tim34 & 0xFF)
    # off 0x120: TIMER0 base 0x01C20000
    words[0x120 // 4] = v.TIMER0_BASE
    return b"".join(struct.pack("<I", w) for w in words)


def _add_piano_and_clock(
    code: bytes, type_word: int = 0x6E70_6E6F, cpu_hz: int = 456_000_000
) -> bytes:
    """Append synthetic PIANO_TYPE_WORD check and CPU_HZ / half literals."""
    arr = bytearray(code)
    # Extend to at least 0x200 bytes
    if len(arr) < 0x200:
        arr.extend(b"\x00" * (0x200 - len(arr)))
    # off 0x140: LDR r3, [pc, #0x10] -> ea = 0x158
    struct.pack_into("<I", arr, 0x140, 0xE59F_3010)
    # off 0x144: CMP r6, r3
    struct.pack_into("<I", arr, 0x144, 0xE156_0003)
    # off 0x158: type_word
    struct.pack_into("<I", arr, 0x158, type_word)
    # off 0x160: CPU_HZ, off 0x164: CPU_HZ // 2
    struct.pack_into("<I", arr, 0x160, cpu_hz)
    struct.pack_into("<I", arr, 0x164, cpu_hz // 2)
    return bytes(arr)


def _write_rust_fixtures(
    tmp_path: Path,
    *,
    timer_irq: int = 22,
    piano_type_word: int = 0x6E70_6E6F,
    cnsp_offset: int = 0x2C,
    cpu_hz: int = 456_000_000,
    timer_hz: int = 24_000,
) -> tuple[Path, Path, Path]:
    boot = tmp_path / "boot.rs"
    boot.write_text(f"pub const TIMER_IRQ: u32 = {timer_irq};\n", encoding="utf-8")
    lib = tmp_path / "library.rs"
    lib.write_text(
        f"pub const PIANO_TYPE_WORD: u32 = 0x{piano_type_word:08X};\n"
        f"pub const BACKUP_CNSP_OFFSET: usize = {cnsp_offset:#x};\n",
        encoding="utf-8",
    )
    tb = tmp_path / "tick_budget.rs"
    tb.write_text(
        f"pub const CPU_HZ: u64 = {cpu_hz};\npub const TIMER_HZ: u64 = {timer_hz};\n",
        encoding="utf-8",
    )
    return boot, lib, tb


def _write_fw_and_ns4b(
    tmp_path: Path, code0: bytes, code1: bytes, cnsp_offset: int = 0x2C
) -> tuple[Path, Path]:
    fw_dir = tmp_path / "fw"
    fw_dir.mkdir()
    (fw_dir / "bank0_CODE.bin").write_bytes(code0)
    (fw_dir / "bank1_CODE.bin").write_bytes(code1)
    ns4b = tmp_path / "factory.ns4b"
    blob = bytearray(0x100)
    blob[0x10:0x14] = b"CBIN"
    blob[0x10 + cnsp_offset : 0x10 + cnsp_offset + 4] = b"CNSP"
    ns4b.write_bytes(blob)
    return fw_dir, ns4b


def test_parse_rust_int_const_hex_and_dec(tmp_path: Path) -> None:
    p = tmp_path / "sample.rs"
    p.write_text(
        "pub const A: u32 = 1_234;\n"
        "const B: u32 = 0x6E70_6E6F;\n"
        "pub(crate) const C: usize = 0x2C;\n",
        encoding="utf-8",
    )
    assert v.parse_rust_int_const(p, "A") == 1234
    assert v.parse_rust_int_const(p, "B") == 0x6E70_6E6F
    assert v.parse_rust_int_const(p, "C") == 0x2C
    with pytest.raises(ValueError):
        v.parse_rust_int_const(p, "MISSING")


def test_verify_passes_on_matching_synthetic_fixtures(tmp_path: Path) -> None:
    img = _add_piano_and_clock(_make_timer0_image(22))
    fw_dir, ns4b = _write_fw_and_ns4b(tmp_path, img, img)
    boot, lib, tb = _write_rust_fixtures(tmp_path)
    errors = v.verify(
        fw_dir=fw_dir, ns4b_path=ns4b, boot_rs=boot, library_rs=lib, tick_budget_rs=tb
    )
    assert errors == []


@pytest.mark.parametrize(
    "kwargs",
    [
        {"timer_irq": 21},
        {"piano_type_word": 0x6E70_6E6E},
        {"cnsp_offset": 0x28},
        {"cpu_hz": 300_000_000},
    ],
)
def test_verify_fails_when_any_constant_is_mutated(tmp_path: Path, kwargs: dict[str, int]) -> None:
    img = _add_piano_and_clock(_make_timer0_image(22))
    fw_dir, ns4b = _write_fw_and_ns4b(tmp_path, img, img)
    boot, lib, tb = _write_rust_fixtures(tmp_path, **kwargs)
    errors = v.verify(
        fw_dir=fw_dir, ns4b_path=ns4b, boot_rs=boot, library_rs=lib, tick_budget_rs=tb
    )
    assert errors, f"expected failure for mutation {kwargs}"


def test_main_exits_nonzero_on_missing_explicit_cli_path(tmp_path: Path) -> None:
    rc = v.main(["--fw-dir", str(tmp_path / "nope"), "--ns4b", str(tmp_path / "missing.ns4b")])
    assert rc == 1


def test_main_skips_cleanly_when_defaults_are_absent(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    monkeypatch.setattr(v, "DEFAULT_FW_DIR", tmp_path / "absent_fw")
    monkeypatch.setattr(v, "DEFAULT_NS4B", tmp_path / "absent.ns4b")
    assert v.main([]) == 0
