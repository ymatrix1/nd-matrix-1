"""Unit and negative-mutation tests for `tools/verify_core_synth_w18_provenance.py`."""

from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))

import verify_core_synth_w18_provenance as w18  # noqa: E402


def _write_mutated(tmp_path: Path, src: Path, old: str, new: str) -> Path:
    text = src.read_text(encoding="utf-8")
    assert old in text, f"target substring not found in {src}: {old!r}"
    out = tmp_path / src.name
    out.write_text(text.replace(old, new, 1), encoding="utf-8")
    return out


def test_repo_files_pass_verification() -> None:
    errors, notes = w18.verify_all(bank0_path=None, bank0_required=False)
    assert errors == [], errors
    assert any("SUPERSAW_OUTER_CENTS" in n for n in notes)
    assert any("SKIP bank0_CODE.bin" in n for n in notes)


def test_corrupted_supersaw_voices_fails(tmp_path: Path) -> None:
    mut = _write_mutated(
        tmp_path,
        w18.MEASURED_RS,
        "pub const SUPERSAW_VOICES: usize = 16;",
        "pub const SUPERSAW_VOICES: usize = 14;",
    )
    errors, _ = w18.verify_all(measured_path=mut)
    assert any("SUPERSAW_VOICES" in e for e in errors), errors


def test_corrupted_noise_gain_fails(tmp_path: Path) -> None:
    mut = _write_mutated(
        tmp_path,
        w18.P_TABLE_RS,
        "const NOISE: PBlock = row(0.4, 0.5, 1.0);",
        "const NOISE: PBlock = row(0.9, 0.5, 1.0);",
    )
    errors, _ = w18.verify_all(p_table_path=mut)
    assert any("NOISE.gain" in e for e in errors), errors


def test_corrupted_gain_per_p16_fails(tmp_path: Path) -> None:
    mut = _write_mutated(
        tmp_path,
        w18.P_WORDS_RS,
        "pub const GAIN_PER_P16: f32 = 1.6;",
        "pub const GAIN_PER_P16: f32 = 2.0;",
    )
    errors, _ = w18.verify_all(p_words_path=mut)
    assert any("engine_gain" in e for e in errors), errors


def test_corrupted_oracle_super_row_fails(tmp_path: Path) -> None:
    mut = _write_mutated(
        tmp_path,
        w18.P_WORDS_RS,
        "pub const ORACLE_SUPER_ROW: f32 = 1.9;",
        "pub const ORACLE_SUPER_ROW: f32 = 2.5;",
    )
    errors, _ = w18.verify_all(p_words_path=mut)
    assert any("ORACLE_SUPER_ROW" in e for e in errors), errors


def test_corrupted_preset_amp_decay_fails(tmp_path: Path) -> None:
    mut = _write_mutated(
        tmp_path,
        w18.SAMPLE_PRESET_RS,
        "pub const PRESET_AMP_DECAY_SEC: f32 = 45.0;",
        "pub const PRESET_AMP_DECAY_SEC: f32 = 12.0;",
    )
    errors, _ = w18.verify_all(sample_preset_path=mut)
    assert any("PRESET_AMP_DECAY_SEC" in e for e in errors), errors


def test_corrupted_fw_table_index_max_fails(tmp_path: Path) -> None:
    mut = _write_mutated(
        tmp_path,
        w18.FW_FILTER_RS,
        "pub const FW_TABLE_INDEX_MAX: usize = 127;",
        "pub const FW_TABLE_INDEX_MAX: usize = 100;",
    )
    errors, _ = w18.verify_all(fw_filter_path=mut)
    assert any("TABLE_B_BITS len" in e for e in errors), errors


def test_missing_explicit_bank0_path_fails(tmp_path: Path) -> None:
    missing = tmp_path / "does_not_exist_bank0.bin"
    rc = w18.main(["--bank0", str(missing)])
    assert rc == 1
