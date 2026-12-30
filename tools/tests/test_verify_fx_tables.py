"""Unit tests for ``tools/verify_fx_tables.py``."""

from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
sys.path.insert(0, str(ROOT / "tools"))

import verify_fx_tables as vft  # noqa: E402


def test_eq_bass_and_treble_corners_match_tables_rs() -> None:
    res = vft.verify_eq_corners_and_gain()
    assert len(res["bass_hz"]) == 3
    assert len(res["treble_hz"]) == 3
    for label, hz in res["bass_hz"].items():
        want = vft.parse_rust_f32(vft.TABLES_RS, "EQ_BASS_HZ")
        assert abs(hz - want) < 0.01, f"{label}: {hz}"
    for label, hz in res["treble_hz"].items():
        want = vft.parse_rust_f32(vft.TABLES_RS, "EQ_TREBLE_HZ")
        assert abs(hz - want) < 0.01, f"{label}: {hz}"
    assert res["cut_db_per_count_max_err"] < 1e-4
    assert res["boost_db_per_count_63_64_max_err"] < 1e-4


def test_changed_rust_corner_is_reported(tmp_path: Path) -> None:
    eq = vft.verify_eq_corners_and_gain()
    assert vft.eq_corner_mismatches(eq) == []
    text = vft.TABLES_RS.read_text(encoding="utf-8")
    decl = "const EQ_BASS_HZ: f32 = 100.0;"
    assert decl in text
    mutated = tmp_path / "tables.rs"
    mutated.write_text(text.replace(decl, "const EQ_BASS_HZ: f32 = 250.0;"), encoding="utf-8")
    assert vft.eq_corner_mismatches(eq, mutated) == ["EQ_BASS_HZ"]


def test_delay_time_ms_close_to_fw_delay_index() -> None:
    res = vft.compare_delay_time_ms()
    assert res["max_abs_ms"] < 9.0
    assert res["max_rel"] < 0.015
    assert res["gt_1pct_indices"] == [118, 121]


def test_bank0_delay_tables_when_present() -> None:
    offs = vft.check_bank0_delay_tables()
    if offs is None:
        return
    assert offs["fw_delay_table"] == 0x2B8C44
    assert offs["division"] == 0x2B9800
    assert offs["ratio_bits"] == 0x2B9A00
