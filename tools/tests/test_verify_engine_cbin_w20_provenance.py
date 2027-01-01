"""Tests for `tools/verify_engine_cbin_w20_provenance.py`: made-up values and a made-up backup."""

from __future__ import annotations

import struct
import zipfile
from pathlib import Path

import pytest
import testskip
import verify_engine_cbin_w20_provenance as w20

SCHEMA, TAG, PAYLOAD_LEN = 0x1234, 0x07, 12


def _rust(tmp_path: Path, bank: int = 3) -> tuple[Path, Path]:
    settings = tmp_path / "settings_file.rs"
    settings.write_text(
        f"const PAYLOAD_LEN: usize = {PAYLOAD_LEN};\nconst BLOCK_TAG: u8 = {TAG:#x};\n"
        f"const SCHEMA: u16 = {SCHEMA:#x};\n",
        encoding="utf-8",
    )
    program = tmp_path / "program_file.rs"
    program.write_text(
        "pub fn to_live_cbin_file(&self, slot: u16) -> Result<CbinFile, CbinError> {\n"
        f"    let mut file = self.to_cbin_file({bank}, slot)?;\n"
        "    file.header.kind = CbinKind::Live;\n    Ok(file)\n}\n",
        encoding="utf-8",
    )
    return settings, program


def _backup(path: Path, *, tag: int = TAG, schema: int = SCHEMA, slots: int = 8) -> Path:
    with zipfile.ZipFile(path, "w") as z:
        header = bytearray(48)
        struct.pack_into("<H", header, 0x14, schema)
        z.writestr("Settings/S.ns4t", bytes(header) + bytes([tag]) + bytes(PAYLOAD_LEN - 1))
        for slot in range(slots):
            header = bytearray(48)
            header[8:12] = b"ns4l"
            struct.pack_into("<HH", header, 0x0C, 3, slot)
            z.writestr(f"Live/Live {slot}.ns4l", bytes(header))
    return path


def test_matching_backup_passes(tmp_path: Path) -> None:
    assert w20.verify_ns4b(_backup(tmp_path / "a.ns4b"), *_rust(tmp_path)) == []


@pytest.mark.parametrize(
    ("backup", "bank", "word"),
    [
        ({"tag": TAG + 1}, 3, "BLOCK_TAG"),
        ({"schema": SCHEMA + 1}, 3, "SCHEMA"),
        ({"slots": 7}, 3, "found slots"),
        ({}, 4, "bank=3"),
    ],
)
def test_differences_fail(tmp_path: Path, backup: dict[str, int], bank: int, word: str) -> None:
    errors = w20.verify_ns4b(_backup(tmp_path / "a.ns4b", **backup), *_rust(tmp_path, bank))
    assert any(word in e for e in errors), errors


def test_rust_sources_parse() -> None:
    assert w20.parse_settings_spec(w20.SETTINGS_FILE_RS).payload_len > 0
    live = w20.parse_live_spec(w20.PROGRAM_FILE_RS)
    assert live.uses_slot_location and live.sets_live_kind


def test_explicit_missing_ns4b_exits_nonzero(tmp_path: Path) -> None:
    assert w20.main(["--ns4b", str(tmp_path / "does_not_exist.ns4b")]) == 2


@pytest.mark.parametrize(("require", "code"), [("0", 0), ("1", 1)])
def test_absent_data_passes_only_when_not_required(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, require: str, code: int
) -> None:
    absent = (tmp_path / "code", tmp_path / "sram", tmp_path / "backup")
    monkeypatch.setattr(w20, "data_paths", lambda ns4b=None: absent)
    monkeypatch.setenv("NS4_REQUIRE_IMAGES", require)
    assert w20.main([]) == code


def test_real_data() -> None:
    if missing := w20.missing_for_recall(*w20.data_paths()):
        testskip.skip(f"wave 20 tags need {', '.join(missing)}")
    assert w20.main([]) == 0
