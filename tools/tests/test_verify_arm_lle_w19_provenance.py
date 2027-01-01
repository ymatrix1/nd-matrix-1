"""Tests for tools/verify_arm_lle_w19_provenance.py: made-up values, registers and layouts."""

from __future__ import annotations

import struct
import zipfile
from pathlib import Path

import pytest
import testskip
import verify_arm_lle_w19_provenance as v

BASE, IRQ, TYPE_WORD, CNSP_AT, CPU_HZ = 0x1234_5000, 5, 0x6463_6261, 0x14, 1_000_000
EQ, NE, AL = v.EQ, v.NE, 0xE


def cmp_imm(rn: int, value: int) -> int:
    return AL << 28 | 0x0350_0000 | rn << 16 | value


def cmp_reg(rn: int, rm: int) -> int:
    return AL << 28 | 0x0150_0000 | rn << 16 | rm


def mov(cond: int, rd: int, value: int) -> int:
    return cond << 28 | 0x03A0_0000 | rd << 12 | value


def ldr(at: int, rd: int, pool: int) -> int:
    """LDR rd, [pc, #..] at word index ``at`` reading word index ``pool``."""
    return AL << 28 | 0x059F_0000 | rd << 12 | (pool - at - 2) * 4


def _image() -> bytes:
    words = [0] * 64
    words[3] = cmp_imm(9, 1)
    words[7] = ldr(7, 11, 40)
    words[9] = mov(NE, 8, IRQ + 1)
    words[12] = mov(EQ, 8, IRQ)
    words[20] = ldr(20, 12, 41)
    words[21] = cmp_reg(4, 12)
    words[40:44] = [BASE, TYPE_WORD, CPU_HZ, CPU_HZ // 2]
    return struct.pack("<64I", *words)


@pytest.fixture(autouse=True)
def _made_up_base(monkeypatch: pytest.MonkeyPatch, request: pytest.FixtureRequest) -> None:
    if request.node.name != "test_real_data":
        monkeypatch.setattr(v, "TIMER0_BASE", BASE)


def _rust(tmp_path: Path, **changed: int) -> dict[str, Path]:
    c = {"irq": IRQ, "word": TYPE_WORD, "off": CNSP_AT, "cpu": CPU_HZ} | changed
    boot, lib, tick = (tmp_path / n for n in ("boot.rs", "library.rs", "tick_budget.rs"))
    boot.write_text(f"pub const TIMER_IRQ: u32 = {c['irq']};\n", encoding="utf-8")
    lib.write_text(
        f"pub const PIANO_TYPE_WORD: u32 = {c['word']:#x};\n"
        f"pub const BACKUP_CNSP_OFFSET: usize = {c['off']:#x};\n",
        encoding="utf-8",
    )
    tick.write_text(
        f"pub const CPU_HZ: u64 = {c['cpu']};\npub const TIMER_HZ: u64 = 1_000;\n",
        encoding="utf-8",
    )
    return {"boot_rs": boot, "library_rs": lib, "tick_budget_rs": tick}


def _data(tmp_path: Path, *, odd_entry: bool = False) -> tuple[Path, Path]:
    fw_dir = tmp_path / "fw"
    fw_dir.mkdir()
    for path in v.firmware_files(fw_dir):
        path.write_bytes(_image())
    ns4b = tmp_path / "factory.ns4b"
    good = b"CBIN" + bytes(CNSP_AT - 4) + b"CNSP"
    with zipfile.ZipFile(ns4b, "w") as z:
        z.writestr("a.npno", good)
        z.writestr("b.npno", b"CBIN" + bytes(CNSP_AT) if odd_entry else good)
    return fw_dir, ns4b


def test_parse_rust_int_const_hex_and_dec(tmp_path: Path) -> None:
    p = tmp_path / "sample.rs"
    p.write_text(
        "pub const A: u32 = 1_234;\nconst B: u32 = 0x12_34;\npub(crate) const C: usize = 0x9;\n",
        encoding="utf-8",
    )
    assert [v.parse_rust_int_const(p, n) for n in "ABC"] == [1234, 0x1234, 9]
    with pytest.raises(ValueError):
        v.parse_rust_int_const(p, "MISSING")


def test_matching_data_passes(tmp_path: Path) -> None:
    fw_dir, ns4b = _data(tmp_path)
    assert v.verify(fw_dir=fw_dir, ns4b_path=ns4b, **_rust(tmp_path)) == []


@pytest.mark.parametrize(
    "changed",
    [{"irq": IRQ + 1}, {"word": TYPE_WORD + 1}, {"off": CNSP_AT - 4}, {"cpu": CPU_HZ + 2000}],
)
def test_a_changed_constant_fails(tmp_path: Path, changed: dict[str, int]) -> None:
    fw_dir, ns4b = _data(tmp_path)
    assert v.verify(fw_dir=fw_dir, ns4b_path=ns4b, **_rust(tmp_path, **changed))


def test_one_entry_without_cnsp_fails(tmp_path: Path) -> None:
    fw_dir, ns4b = _data(tmp_path, odd_entry=True)
    errors = v.verify(fw_dir=fw_dir, ns4b_path=ns4b, **_rust(tmp_path))
    assert any("1 of 2" in e for e in errors), errors


def test_missing_explicit_path_fails(tmp_path: Path) -> None:
    assert v.main(["--fw-dir", str(tmp_path), "--ns4b", str(tmp_path / "x.ns4b")]) == 1


@pytest.mark.parametrize(("require", "code"), [("0", 0), ("1", 1)])
def test_absent_data_passes_only_when_not_required(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, require: str, code: int
) -> None:
    monkeypatch.setattr(v, "default_fw_dir", lambda: tmp_path)
    monkeypatch.setattr(v, "default_ns4b", lambda: tmp_path / "absent.ns4b")
    monkeypatch.setenv("NS4_REQUIRE_IMAGES", require)
    assert v.main([]) == code


def test_real_data() -> None:
    files = (*v.firmware_files(v.default_fw_dir()), v.default_ns4b())
    if gone := [str(p) for p in files if not p.is_file()]:
        testskip.skip(f"wave 19 tags need {', '.join(gone)}")
    assert v.main([]) == 0
