"""Unit and negative-mutation tests for `tools/verify_core_synth_w18_provenance.py`."""

from __future__ import annotations

import csv
import math
import struct
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))

import testskip  # noqa: E402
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


def test_real_bank0_passes_verification() -> None:
    bank0, _ = w18._resolve_bank0(None)
    if bank0 is None or not bank0.is_file():
        testskip.skip("OS v1.66 bank0_CODE.bin not found (verify_core_synth_w18_provenance)")
    errors, notes = w18.verify_all(bank0_path=bank0, bank0_required=True)
    assert errors == [], errors
    assert any("FW_CLIP_LIMIT OK" in n for n in notes)


def test_missing_bank0_fails_only_when_images_are_required(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    for name in w18.BANK0_ENV:
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setattr(w18, "DEFAULT_BANK0", tmp_path / "bank0_CODE.bin")
    monkeypatch.setenv("NS4_REQUIRE_IMAGES", "0")
    assert w18.main([]) == 0
    monkeypatch.setenv("NS4_REQUIRE_IMAGES", "1")
    assert w18.main([]) == 1


def _csv_with_super_ratios(tmp_path: Path, cents: float, scale: float = 1.0) -> Path:
    """A CSV copy with every SUPER unison ratio moved to `cents_in * scale + cents`."""
    with w18.P_WORDS_CSV.open(encoding="utf-8", newline="") as fh:
        rows = list(csv.DictReader(fh))
    for row in rows:
        if 22 <= int(row["type"]) <= 26 and -32 <= int(row["p_index"]) <= -17:
            ratio = w18._word_to_f32(int(row["word"], 16))
            moved = 2.0 ** ((1200.0 * math.log2(ratio) * scale + cents) / 1200.0)
            row["word"] = f"0x{struct.unpack('<I', struct.pack('<f', moved))[0]:08x}"
    out = tmp_path / "synth-p-words.csv"
    with out.open("w", encoding="utf-8", newline="") as fh:
        writer = csv.DictWriter(fh, fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)
    return out


def test_shifted_super_ratios_are_not_symmetric(tmp_path: Path) -> None:
    errors, _ = w18.verify_all(p_words_csv=_csv_with_super_ratios(tmp_path, 3.0))
    assert any("not symmetric" in e for e in errors), errors


def test_rescaled_super_ratios_break_the_spacing(tmp_path: Path) -> None:
    errors, _ = w18.verify_all(p_words_csv=_csv_with_super_ratios(tmp_path, 0.0, 1.25))
    assert any("spacing differs" in e for e in errors), errors


@pytest.mark.parametrize(
    ("old", "new"),
    [
        ("(`22..=26`)\n/// write", "(`22..=25`)\n/// write"),
        ("spaced `10.0` cents", "spaced `12.5` cents"),
        ("each within `0.0036` cents", "each within `0.0030` cents"),
        ("(max err `1.21e-8`)", "(max err `1.00e-8`)"),
        ("`-75.0 .. +75.0` cents", "`-70.0 .. +75.0` cents"),
        ("`+18.75` cents narrower", "`+17.75` cents narrower"),
    ],
)
def test_corrupted_cited_figure_fails(tmp_path: Path, old: str, new: str) -> None:
    mut = _write_mutated(tmp_path, w18.MEASURED_RS, old, new)
    errors, _ = w18.verify_all(measured_path=mut)
    assert errors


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
