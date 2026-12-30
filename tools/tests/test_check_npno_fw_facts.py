"""Unit tests for `tools/check_npno_fw_facts.py` using synthetic in-memory fixtures."""

from __future__ import annotations

import struct
import zipfile
from pathlib import Path

import check_npno_fw_facts as mod


def _synthetic_header(
    *,
    version: int = mod.VERSION_V6,
    cls: int = 5,
    soft_flag: int = 1,
    release_type: int = 0,
    string_res: int = 1,
    key_code: int = 46,
    max_note: int = 108,
) -> bytes:
    buf = bytearray(mod.HEADER_LEN)
    for off in mod.VERSION_OFFSETS:
        struct.pack_into(">H", buf, off, version)
    buf[mod.CLASS_BYTE] = cls
    buf[mod.SOFT_FLAG] = soft_flag
    buf[mod.RELEASE_TYPE] = release_type
    buf[mod.STRING_RES_FLAG] = string_res
    buf[mod.KEY_RELEASE_CODE : mod.KEY_RELEASE_CODE + 128] = bytes([key_code]) * 128
    buf[mod.KEYMAP : mod.KEYMAP + 128] = bytes([0xFF]) * 128
    for n in range(21, max_note + 1):
        buf[mod.KEYMAP + n] = 60
    return bytes(buf)


def _write_zip(path: Path, headers: list[bytes]) -> None:
    with zipfile.ZipFile(path, "w") as zf:
        for i, hdr in enumerate(headers):
            zf.writestr(f"Piano/Sound{i}.npno", hdr)


def test_release_law_matches_arm_within_bound() -> None:
    ok, worst_err, worst_code = mod.check_release_law()
    assert ok
    assert worst_code == 83
    assert worst_err < 0.0222


def test_check_bank_accepts_valid_synthetic_headers(tmp_path: Path) -> None:
    bank = tmp_path / "synthetic.ns4b"
    _write_zip(
        bank,
        [
            _synthetic_header(cls=5, soft_flag=1, release_type=0, string_res=1, key_code=46),
            _synthetic_header(cls=7, soft_flag=0, release_type=1, string_res=0, key_code=13),
            _synthetic_header(cls=2, soft_flag=1, release_type=2, string_res=0, key_code=57),
        ],
    )
    rep = mod.check_bank(bank)
    assert rep.ok(expect_factory_counts=False)
    assert rep.files == 3
    assert rep.harpsichords == 1
    assert rep.soft_zero == 1
    assert dict(rep.release_types) == {0: 1, 1: 1, 2: 1}
    assert rep.string_res_zero == 2
    assert rep.krc_min == 13
    assert rep.krc_max == 57
    assert rep.max_mapped_note == 108


def test_check_bank_rejects_bad_version_and_mapped_overlap(tmp_path: Path) -> None:
    bank = tmp_path / "bad.ns4b"
    _write_zip(
        bank,
        [
            _synthetic_header(version=0x0450, max_note=122),
        ],
    )
    rep = mod.check_bank(bank)
    assert not rep.ok(expect_factory_counts=False)
    assert rep.bad_version == 1
    assert rep.max_mapped_note == 122


def test_check_arm_string_res_gate_synthetic() -> None:
    # Minimal buffer covering 0xC00AF0FC..0xC00BD7EC relative to 0xC00AF000.
    base = 0xC00A_F000
    buf = bytearray(0xC00B_D800 - base)
    for add_pc, ldrb_pc, cmp_pc, beq_pc in mod.STRING_RES_GATES:
        struct.pack_into("<I", buf, add_pc - base, 0xE283_3A06)  # add r3, r3, #0x6000
        struct.pack_into("<I", buf, ldrb_pc - base, 0xE5D3_341C)  # ldrb r3, [r3, #0x41C]
        struct.pack_into("<I", buf, cmp_pc - base, 0xE353_0000)  # cmp r3, #0
        struct.pack_into("<I", buf, beq_pc - base, 0x0AFF_FF00)  # beq ...
    ok, detail = mod.check_arm_string_res_gate(bytes(buf), base=base)
    assert ok
    assert "0x641c" in detail


def test_main_skips_when_bank_absent(tmp_path: Path, capsys) -> None:
    rc = mod.main([str(tmp_path / "missing.ns4b"), str(tmp_path / "missing.bin")])
    assert rc == 0
    assert "SKIPPED:" in capsys.readouterr().out


def test_constants_are_read_from_the_rust_sources(tmp_path: Path) -> None:
    src = mod.FW_FACTS_RS.read_text(encoding="utf-8")
    decl = "const REF_TAU_S: f32 = 0.044;"
    assert decl in src
    mutated = tmp_path / "fw_facts.rs"
    mutated.write_text(src.replace(decl, "const REF_TAU_S: f32 = 0.05;"), encoding="utf-8")
    assert mod.rust_const(mod.FW_FACTS_RS, "REF_TAU_S") == mod.REF_TAU_S
    assert mod.rust_const(mutated, "REF_TAU_S") == 0.05
