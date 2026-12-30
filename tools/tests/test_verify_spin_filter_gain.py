"""Unit tests for tools/verify_spin_filter_gain.py."""

from __future__ import annotations

import pytest
from verify_spin_filter_gain import (
    inspect_mod2_spin,
    parse_filter_gain_table,
    parse_mod2_spin_constants,
    verify_filter_gain,
)


def test_filter_gain_matches_oracle_csv() -> None:
    checks = verify_filter_gain()
    by_model = {c.model: c for c in checks}
    assert set(by_model) == {"BandPass", "HighPass", "Ladder24", "Lp12", "Lp24"}

    assert by_model["BandPass"].n == 1
    assert abs(by_model["BandPass"].err_db - (-0.02)) < 1e-9

    assert by_model["HighPass"].n == 4
    assert abs(by_model["HighPass"].err_db) < 1e-9

    assert by_model["Ladder24"].n == 4
    assert abs(by_model["Ladder24"].err_db) < 0.003

    assert by_model["Lp12"].n == 5
    assert by_model["Lp12"].excluded == ("Glow Chords Whl",)
    assert abs(by_model["Lp12"].err_db) < 0.003

    assert by_model["Lp24"].n == 7
    assert abs(by_model["Lp24"].err_db) < 0.005


def test_filter_gain_rejects_bad_gap_and_missing_arm() -> None:
    rs_ok = """
        FilterModel::Lp12 => 4.65,
        FilterModel::Lp24 => 5.26,
        FilterModel::Ladder24 => 1.17,
        FilterModel::HighPass => 3.62,
        FilterModel::BandPass => 0.0,
    """
    bad_csv = (
        "program,filter_model,oracle_filter_gain_db,native_filter_gain_db,gap_db\n"
        "bad,Lp12,5.0,1.0,9.0\n"
    )
    with pytest.raises(ValueError, match="gap_db"):
        verify_filter_gain(rs_text=rs_ok, csv_text=bad_csv)

    with pytest.raises(ValueError, match="missing FilterModel"):
        parse_filter_gain_table("FilterModel::Lp12 => 4.65,")


def test_mod2_spin_constants_show_firmware_divergences() -> None:
    report = inspect_mod2_spin()
    assert len(report.constants) == 9
    assert report.constants["ENS_BASE_MS"] == 9.0
    assert report.ens_center_frames == 167.0
    assert abs(report.ens_center_ms - 3.848) < 0.01
    assert report.constants["ENS_BASE_MS"] > 2.0 * report.ens_center_ms

    assert report.ens_table_len == 1025
    assert abs(report.ens_table_peak_frames - 136.8) < 0.1
    assert abs(report.ens_table_peak_ms - 3.152) < 0.01
    assert abs(report.constants["ENS_DEPTH_MS"] - report.ens_table_peak_ms) > 0.1

    assert report.constants["ENS_WET"] == 0.6
    assert report.ens_gain_word == 0.5
    assert report.spin_speed_min_word == 0x261C
    assert report.spin_speed_max_word == 0x261C


def test_mod2_spin_parser_rejects_missing_constant() -> None:
    with pytest.raises(ValueError, match="missing mod2_spin constants"):
        parse_mod2_spin_constants("const SPIN_RAMP_TAU_S: f32 = 0.8;")
