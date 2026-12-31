"""Tests for tools/verify_synth_filter_drive.py (including negative mutation tests)."""

from __future__ import annotations

from pathlib import Path

import testskip
import verify_synth_filter_drive as v


def test_committed_csv_checks_pass() -> None:
    ok_f, msgs_f = v.verify_filter_law()
    assert ok_f, msgs_f
    ok_l, msgs_l = v.verify_ladder_law()
    assert ok_l, msgs_l
    ok_d, msgs_d = v.verify_voice_drive_csv()
    assert ok_d, msgs_d


def test_optional_binary_checks_pass_or_skip() -> None:
    ok_b, msgs_b = v.verify_voice_drive_bank0()
    assert ok_b, msgs_b
    ok_c, msgs_c = v.verify_voice_drive_curves()
    assert ok_c, msgs_c
    if any("SKIP" in m for m in msgs_b + msgs_c):
        testskip.skip("optional firmware images absent")


def test_explicit_missing_flag_errors(tmp_path: Path) -> None:
    missing = tmp_path / "nope.bin"
    ok_b, msgs_b = v.verify_voice_drive_bank0(bank0_path=missing, explicit=True)
    assert not ok_b
    assert "FAIL" in msgs_b[0]
    ok_c, msgs_c = v.verify_voice_drive_curves(sram_path=missing, explicit=True)
    assert not ok_c
    assert "FAIL" in msgs_c[0]
    assert v.main(["--bank0-code", str(missing)]) == 1
    assert v.main(["--pno-core2-sram", str(missing)]) == 1


def test_negative_mutation_filter_law_span(tmp_path: Path) -> None:
    mutated = v.RS_FILTER_LAW.read_text(encoding="utf-8").replace(
        "RES_POSITION_SPAN: f32 = 128.0;",
        "RES_POSITION_SPAN: f32 = 120.0;",
    )
    rs = tmp_path / "fw_filter_law.rs"
    rs.write_text(mutated, encoding="utf-8")
    ok, msgs = v.verify_filter_law(rs_path=rs)
    assert not ok
    assert any("res_position: FAIL" in m for m in msgs)


def test_negative_mutation_filter_law_unit_base(tmp_path: Path) -> None:
    mutated = v.RS_FILTER_LAW.read_text(encoding="utf-8").replace(
        "UNIT_2F_BASE: f32 = 1.0;",
        "UNIT_2F_BASE: f32 = 1.02;",
    )
    rs = tmp_path / "fw_filter_law.rs"
    rs.write_text(mutated, encoding="utf-8")
    ok, msgs = v.verify_filter_law(rs_path=rs)
    assert not ok
    assert any("unit_2f_base: FAIL" in m for m in msgs)


def test_negative_mutation_ladder_law_knob_max(tmp_path: Path) -> None:
    mutated = v.RS_LADDER_LAW.read_text(encoding="utf-8").replace(
        "LADDER_KNOB_MAX: f32 = 117.0;",
        "LADDER_KNOB_MAX: f32 = 115.0;",
    )
    rs = tmp_path / "fw_ladder_law.rs"
    rs.write_text(mutated, encoding="utf-8")
    ok, msgs = v.verify_ladder_law(rs_path=rs)
    assert not ok
    assert any("knob_max: FAIL" in m for m in msgs)


def test_negative_mutation_voice_drive_words(tmp_path: Path) -> None:
    if not v.DEFAULT_BANK0_CODE.is_file():
        testskip.skip("bank0_CODE.bin absent")
    mutated = v.RS_VOICE_DRIVE.read_text(encoding="utf-8").replace(
        "[(0.9, 0.46), (1.5, 0.28), (2.5, 0.2), (4.0, 0.16)]",
        "[(0.9, 0.47), (1.5, 0.28), (2.5, 0.2), (4.0, 0.16)]",
    )
    rs = tmp_path / "fw_voice_drive.rs"
    rs.write_text(mutated, encoding="utf-8")
    ok, msgs = v.verify_voice_drive_bank0(rs_path=rs, explicit=True)
    assert not ok
    assert any("LADDER_WORDS[0]: FAIL" in m for m in msgs)


def test_negative_mutation_voice_drive_curve(tmp_path: Path) -> None:
    if not v.DEFAULT_PNO_CORE2_SRAM.is_file():
        testskip.skip("core2_sram.bin absent")
    mutated = v.RS_VOICE_DRIVE.read_text(encoding="utf-8").replace(
        "[0.94429, 2.88665,",
        "[0.99429, 2.88665,",
    )
    rs = tmp_path / "fw_voice_drive.rs"
    rs.write_text(mutated, encoding="utf-8")
    ok, msgs = v.verify_voice_drive_curves(rs_path=rs, explicit=True)
    assert not ok
    assert any("curve_ladder: FAIL" in m for m in msgs)
