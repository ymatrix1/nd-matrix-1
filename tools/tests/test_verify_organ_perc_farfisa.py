"""Unit tests for `tools/verify_organ_perc_farfisa.py`."""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import verify_organ_perc_farfisa as v


def test_ring_word_folds_and_respects_top_fold() -> None:
    assert v.ring_word(24, False, True) == 0
    assert v.ring_word(21, False, True) == 9
    assert v.ring_word(108, False, True) == 72
    assert v.ring_word(21, True, True) == 4
    assert v.ring_word(108, True, True) == 67
    assert v.ring_word(21, False, False) is None
    assert v.ring_word(103, False, False) is None


def test_perc_csvs_match_ring_word() -> None:
    checked, mismatches = v.check_perc_csvs()
    assert checked == 176
    assert mismatches == 0


def test_check_perc_bank0_rejects_foreign_image() -> None:
    res = v.check_perc_bank0(b"\x00" * 0x28_0000)
    assert res["ok"] is False
    assert res["found_offset"] is None


def test_parse_rust_pairs_extracts_tuples() -> None:
    src = "pub(super) const FOO: [(f32, f32); 2] = [\n    (10.5, -1.25),\n    (20.0, 0.5),\n];\n"
    assert v.parse_rust_pairs(src, "FOO") == [(10.5, -1.25), (20.0, 0.5)]


def test_farfisa_tables_match_csv_exactly() -> None:
    res = v.check_farfisa_tables()
    assert res[0]["count"] == 57
    assert res[1]["count"] == 53
    for s in (0, 1):
        assert res[s]["ok"] is True
        assert res[s]["max_hz_err"] == 0.0
        assert res[s]["max_db_err"] == 0.0


def test_perc_constants_follow_the_rust_source() -> None:
    src = (v.ROOT / v.RUST_PERC).read_text(encoding="utf-8")
    assert v.perc_constants(src) == v.PERC
    changed = src.replace("127.0 / 524_288.0", "127.0 / 262_144.0")
    assert v.perc_constants(changed)["unit"] == 2.0 * v.PERC["unit"]
    changed = src.replace("0x238e_51d0_1963_b74f", "0x1")
    assert v.perc_constants(changed)["table_fnv"] == 1
