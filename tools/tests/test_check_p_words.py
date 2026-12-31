from __future__ import annotations

import shutil
from pathlib import Path

import check_p_words as cpw
import pytest


def test_real_repo_csvs_and_p_words_pass():
    errors = cpw.verify_tables(
        cpw.P_WORDS_RS.read_text(encoding="utf-8"),
        cpw.load_base_words(cpw.WORDS_CSV),
        cpw.load_analog_types(cpw.TYPES_CSV),
        cpw.load_oracle_u0(cpw.ORACLE_CSV),
    )
    assert errors == []


def test_parse_rust_consts_errors_when_missing():
    with pytest.raises(ValueError, match="GAIN_PER_P16"):
        cpw.parse_rust_consts("const FOO: f32 = 1.0;")
    with pytest.raises(ValueError, match="ROWS"):
        cpw.parse_rust_consts(
            "pub const GAIN_PER_P16: f32 = 1.6;\npub const ORACLE_SUPER_ROW: f32 = 1.9;"
        )


def test_verify_tables_detects_sync_and_super_mismatch():
    src = cpw.P_WORDS_RS.read_text(encoding="utf-8")
    base = cpw.load_base_words(cpw.WORDS_CSV)
    types = cpw.load_analog_types(cpw.TYPES_CSV)
    oracle = cpw.load_oracle_u0(cpw.ORACLE_CSV)

    base[30][16] = 0x3E800000
    base[22].pop(-17)
    errors = cpw.verify_tables(src, base, types, oracle)
    assert any("sync type 30" in e for e in errors)
    assert any("SUPER types with P[-17]" in e for e in errors)


def test_compare_base_captures_checks_keys_and_words():
    base = cpw.load_base_words(cpw.WORDS_CSV)
    fresh = {t: dict(b) for t, b in base.items()}
    count, errors = cpw.compare_base_captures(base, fresh)
    assert count > 0
    assert errors == []

    fresh[30][16] = 0x3E800000
    fresh[22].pop(-17)
    _, errors = cpw.compare_base_captures(base, fresh)
    assert any("missing 1 base row" in e for e in errors)
    assert any("differs in 1 base word" in e for e in errors)


def test_main_fails_on_missing_capture_path(tmp_path: Path, capsys):
    rc = cpw.main(["--capture", str(tmp_path / "missing.csv")])
    assert rc == 1
    out = capsys.readouterr().out
    assert "missing --capture path" in out


def test_main_accepts_matching_capture_csv(tmp_path: Path, capsys):
    cap = tmp_path / "capture.csv"
    shutil.copyfile(cpw.WORDS_CSV, cap)
    rc = cpw.main(["--capture", str(cap)])
    assert rc == 0
    out = capsys.readouterr().out
    assert "check_p_words OK (consistency)" in out
    assert "compared" in out
