"""Unit tests for tools/verify_telemetry_sustain.py.

No firmware instruction words are rebuilt here (D20): the decoders are tested with made-up
registers and operands, and the check composition with the decoders replaced by fakes.
"""

from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))

import testskip  # noqa: E402
import verify_telemetry_sustain as vts  # noqa: E402

PREDICATES = (
    "_is_mov_imm",
    "_is_cmp_imm",
    "_is_add_imm",
    "_is_ls_imm",
    "_is_add_lsl",
    "_is_beq",
)
CHECKS = ("oled_count", "oled_bytes_layout", "led_positions", "sostenuto_guards")


def _dp_imm(op: int, rn: int, rd: int, imm8: int) -> int:
    return (0xE << 28) | (1 << 25) | (op << 21) | (rn << 16) | (rd << 12) | imm8


def test_immediate_decoders_on_made_up_operands() -> None:
    assert vts._is_mov_imm(_dp_imm(0xD, 0, 7, 0x5A), rd=7, val=0x5A)
    assert not vts._is_mov_imm(_dp_imm(0xD, 0, 7, 0x5A), rd=7, val=0x5B)
    assert vts._is_cmp_imm(_dp_imm(0xA, 9, 0, 0x33), rn=9, val=0x33)
    assert not vts._is_cmp_imm(_dp_imm(0xA, 9, 0, 0x33), rn=8, val=0x33)
    assert vts._is_add_imm(_dp_imm(0x4, 8, 9, 0x11), rn=8, rd=9, val=0x11)
    assert not vts._is_add_imm(_dp_imm(0x4, 8, 9, 0x11), rn=8, rd=9, val=0x12)


def test_other_decoders_on_made_up_operands() -> None:
    ldr = (
        (0xE << 28) | (1 << 26) | (1 << 24) | (1 << 23) | (1 << 20) | (9 << 16) | (7 << 12) | 0x123
    )
    args = {"is_load": True, "is_byte": False, "rn": 9, "rd": 7}
    assert vts._is_ls_imm(ldr, offset=0x123, **args)
    assert not vts._is_ls_imm(ldr, offset=0x124, **args)
    add = (0xE << 28) | (0x4 << 21) | (9 << 16) | (8 << 12) | (3 << 7) | 5
    assert vts._is_add_lsl(add, rn=9, rd=8, rm=5, shift=3)
    assert not vts._is_add_lsl(add, rn=9, rd=8, rm=5, shift=4)
    beq = (0x0A << 24) | 2  # made-up address 0x1000, two words ahead of pc
    assert vts._is_beq(0x1000, beq, 0x1010)
    assert not vts._is_beq(0x1000, beq, 0x1014)
    assert not vts._is_beq(0x1000, (0x1A << 24) | 2, 0x1010)  # bne


def _fake_images(monkeypatch, fail: str | None = None) -> None:
    """Every decoder says yes, except the one named `fail`."""
    for name in PREDICATES:
        monkeypatch.setattr(vts, name, lambda *a, _n=name, **k: _n != fail)
    ptrs = iter((0x8000C0C0, 0x8000C0E0, 0x8000C100, 0x8000C120))

    def u32(buf: bytes, base: int, addr: int) -> int:
        if 0x80001704 <= addr <= 0x80001710:
            return 0x1000
        return next(ptrs) if addr == 0x1000 else 0

    monkeypatch.setattr(vts, "_u32", u32)
    monkeypatch.setattr(vts, "_decode_bl_target", lambda *_: 0xC00770B4)


def test_all_checks_pass_when_every_decoder_matches(monkeypatch) -> None:
    _fake_images(monkeypatch)
    assert [(n, ok) for n, ok, _ in vts.run_all(b"", b"")] == [(n, True) for n in CHECKS]


def test_an_inverted_sostenuto_branch_fails(monkeypatch) -> None:
    _fake_images(monkeypatch, fail="_is_beq")
    ok, _ = vts.verify_sostenuto_guards(b"")
    assert not ok


def test_a_changed_rust_constant_fails(monkeypatch) -> None:
    _fake_images(monkeypatch)
    monkeypatch.setattr(vts, "rust_const", lambda name: 3)
    assert not vts.verify_oled_count(b"")[0]
    assert not vts.verify_oled_bytes_and_layout(b"")[0]


def test_rust_constants_are_read(tmp_path: Path) -> None:
    src = tmp_path / "t.rs"
    src.write_text("pub const LED_POSITIONS: usize = 2 * (3 + 4);\n", encoding="utf-8")
    assert vts.rust_const("LED_POSITIONS", src) == 14
    assert (vts.rust_const("OLED_COUNT"), vts.rust_const("OLED_BYTES")) == (2, 1024)


def test_checks_against_the_real_images() -> None:
    code, sram = ROOT / vts.DEFAULT_CODE, ROOT / vts.DEFAULT_SRAM
    if not (code.is_file() and sram.is_file()):
        testskip.skip("needs OS v1.66 bank0_CODE.bin and bank0_SRAM.bin")
    results = vts.run_all(code.read_bytes(), sram.read_bytes())
    assert all(ok for _, ok, _ in results), results


def test_main_fails_when_images_missing(tmp_path: Path, capsys) -> None:
    rc = vts.main(
        ["--code", str(tmp_path / "missing_code"), "--sram", str(tmp_path / "missing_sram")]
    )
    assert rc == 2
    assert "ERROR" in capsys.readouterr().out
