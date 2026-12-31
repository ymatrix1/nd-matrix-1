"""Tests for `tools/verify_engine_cbin_w20_provenance.py` (including negative mutation tests)."""

from __future__ import annotations

import struct
import zipfile
from pathlib import Path

import pytest
import verify_engine_cbin_w20_provenance as w20


def _make_synthetic_ns4b(
    path: Path,
    *,
    settings_tag: int = 0x42,
    settings_schema: int = 0x6C,
    live_bank: int = 0,
) -> None:
    """Create a minimal synthetic `.ns4b` archive with Settings, Live 0..1, and one program."""
    with zipfile.ZipFile(path, "w") as z:
        settings_hdr = bytearray(48)
        settings_hdr[0:4] = b"CBIN"
        settings_hdr[8:12] = b"ns4t"
        struct.pack_into("<H", settings_hdr, 0x14, settings_schema)
        settings_payload = bytearray(76)
        settings_payload[0] = settings_tag
        # bit 168 = 1 (Edt_Sys_kOrganTrigPoint firmware default)
        settings_payload[168 // 8] |= 0x80 >> (168 % 8)
        z.writestr("Settings/Bank 1/Settings.ns4t", bytes(settings_hdr) + bytes(settings_payload))

        for slot in (0, 1):
            hdr = bytearray(48)
            hdr[0:4] = b"CBIN"
            hdr[8:12] = b"ns4l"
            struct.pack_into("<H", hdr, 0x0C, live_bank)
            struct.pack_into("<H", hdr, 0x0E, slot)
            struct.pack_into("<H", hdr, 0x14, 0x0139)
            z.writestr(f"Live/Bank 1/Live {slot}.ns4l", bytes(hdr) + bytes(820))

        prog = bytearray(48 + 820)
        prog[8:12] = b"ns4p"
        bit_a = 45 * 8 + 160
        prog[48 + bit_a // 8] |= 0x80 >> (bit_a % 8)
        z.writestr("Program/Bank A/Test.ns4p", bytes(prog))


def test_repo_tables_verify_cleanly() -> None:
    assert w20.verify_kb_zone(w20.KB_ZONE_RS, w20.KB_ZONE_CSV, w20.EDIT_PARAMS_CSV) == []
    assert w20.verify_organ_sustain_table(w20.ORGAN_PRESET_RS, w20.EDIT_PARAMS_CSV) == []
    assert w20.verify_frames_per_pass(w20.VOLUME_SMOOTH_RS, w20.FX_MOD_CALL_RATE_MD) == []


def test_synthetic_ns4b_passes_and_mutations_fail(tmp_path: Path) -> None:
    good = tmp_path / "good.ns4b"
    _make_synthetic_ns4b(good)
    assert (
        w20.verify_ns4b(
            good,
            w20.SETTINGS_FILE_RS,
            w20.PROGRAM_FILE_RS,
            w20.ORGAN_PRESET_RS,
            w20.EDIT_PARAMS_CSV,
        )
        == []
    )

    bad_tag = tmp_path / "bad_tag.ns4b"
    _make_synthetic_ns4b(bad_tag, settings_tag=0x99)
    errs = w20.verify_ns4b(
        bad_tag, w20.SETTINGS_FILE_RS, w20.PROGRAM_FILE_RS, w20.ORGAN_PRESET_RS, w20.EDIT_PARAMS_CSV
    )
    assert any("BLOCK_TAG" in e for e in errs)

    bad_schema = tmp_path / "bad_schema.ns4b"
    _make_synthetic_ns4b(bad_schema, settings_schema=0x6D)
    errs = w20.verify_ns4b(
        bad_schema,
        w20.SETTINGS_FILE_RS,
        w20.PROGRAM_FILE_RS,
        w20.ORGAN_PRESET_RS,
        w20.EDIT_PARAMS_CSV,
    )
    assert any("SCHEMA" in e for e in errs)

    bad_bank = tmp_path / "bad_bank.ns4b"
    _make_synthetic_ns4b(bad_bank, live_bank=1)
    errs = w20.verify_ns4b(
        bad_bank,
        w20.SETTINGS_FILE_RS,
        w20.PROGRAM_FILE_RS,
        w20.ORGAN_PRESET_RS,
        w20.EDIT_PARAMS_CSV,
    )
    assert any("bank=1" in e for e in errs)


def test_negative_mutation_of_rust_kb_zone(tmp_path: Path) -> None:
    mutated = tmp_path / "kb_zone.rs"
    src = w20.KB_ZONE_RS.read_text(encoding="utf-8").replace("(45, 144, 8)", "(45, 144, 9)", 1)
    mutated.write_text(src, encoding="utf-8")
    errs = w20.verify_kb_zone(mutated, w20.KB_ZONE_CSV, w20.EDIT_PARAMS_CSV)
    assert errs


def test_negative_mutation_of_rust_organ_sustain(tmp_path: Path) -> None:
    mutated = tmp_path / "organ_preset.rs"
    src = w20.ORGAN_PRESET_RS.read_text(encoding="utf-8").replace(
        "unpack_organ_layer_block(&mut r, 144)", "unpack_organ_layer_block(&mut r, 145)", 1
    )
    mutated.write_text(src, encoding="utf-8")
    errs = w20.verify_organ_sustain_table(mutated, w20.EDIT_PARAMS_CSV)
    assert errs


def test_negative_mutation_of_rust_frames_per_pass(tmp_path: Path) -> None:
    mutated = tmp_path / "volume_smooth.rs"
    src = w20.VOLUME_SMOOTH_RS.read_text(encoding="utf-8").replace(
        "const FRAMES_PER_PASS: f32 = 2.0;", "const FRAMES_PER_PASS: f32 = 4.0;", 1
    )
    mutated.write_text(src, encoding="utf-8")
    errs = w20.verify_frames_per_pass(mutated, w20.FX_MOD_CALL_RATE_MD)
    assert errs


def test_explicit_missing_ns4b_exits_nonzero(tmp_path: Path) -> None:
    missing = tmp_path / "does_not_exist.ns4b"
    assert w20.main(["--ns4b", str(missing)]) == 2


def test_default_absent_ns4b_skips_cleanly(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> None:
    monkeypatch.setattr(w20, "DEFAULT_NS4B", tmp_path / "absent.ns4b")
    assert w20.main([]) == 0
