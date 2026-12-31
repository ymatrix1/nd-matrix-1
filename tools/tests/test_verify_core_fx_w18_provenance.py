"""Tests for ``tools/verify_core_fx_w18_provenance.py``."""

from __future__ import annotations

import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))

import verify_core_fx_w18_provenance as w18  # noqa: E402


def test_repo_provenance_passes() -> None:
    rc = w18.main([])
    assert rc == 0


def test_missing_explicit_bank0_fails(tmp_path: Path) -> None:
    missing = tmp_path / "does_not_exist_bank0_CODE.bin"
    rc = w18.main(["--bank0", str(missing)])
    assert rc != 0


def test_corrupted_cmp_response_fails(tmp_path: Path) -> None:
    bad_fw_map = tmp_path / "fw_map.rs"
    text = w18.FW_MAP_RS.read_text(encoding="utf-8")
    mutated = text.replace("0x3DD1_0AC8", "0x3DD1_0AC9", 1)
    assert mutated != text
    bad_fw_map.write_text(mutated, encoding="utf-8")
    assert w18.verify_cmp_response_csv(bad_fw_map, w18.FX_SMALL_ID_LAWS)


def test_corrupted_tone_shelf_gain_fails(tmp_path: Path) -> None:
    bad_fw_map = tmp_path / "fw_map.rs"
    text = w18.FW_MAP_RS.read_text(encoding="utf-8")
    mutated = text.replace("0xBF5279D0", "0xBF5279D1", 1)
    assert mutated != text
    bad_fw_map.write_text(mutated, encoding="utf-8")
    assert w18.verify_tone_tables_csv(bad_fw_map, w18.FX_PARAM_FITS)


def test_corrupted_tone_counts_fails(tmp_path: Path) -> None:
    bad_fw_map = tmp_path / "fw_map.rs"
    text = w18.FW_MAP_RS.read_text(encoding="utf-8")
    mutated = text.replace("[-60, -59, -58", "[-61, -59, -58", 1)
    assert mutated != text
    bad_fw_map.write_text(mutated, encoding="utf-8")
    assert w18.verify_tone_tables_csv(bad_fw_map, w18.FX_PARAM_FITS)


def test_corrupted_reverb_mix_default_fails(tmp_path: Path) -> None:
    bad_mod = tmp_path / "mod.rs"
    shutil.copy2(w18.FX_MOD_RS, bad_mod)
    text = bad_mod.read_text(encoding="utf-8")
    mutated = text.replace("reverb_mix: 38.0 / 127.0", "reverb_mix: 39.0 / 127.0", 1)
    assert mutated != text
    bad_mod.write_text(mutated, encoding="utf-8")
    assert w18.verify_mod_and_dyn_constants(bad_mod, w18.MOD1_DYN_RS)
