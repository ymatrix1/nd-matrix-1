"""Tests for `tools/verify_synth_arp_ptype_morph.py`."""

from __future__ import annotations

import sys
from pathlib import Path

import pytest

TOOLS = Path(__file__).resolve().parents[1]
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import verify_synth_arp_ptype_morph as v  # noqa: E402


def test_arp_pool_span_knots_inside_all_arm_brackets() -> None:
    knots = v.parse_span_knots()
    res = v.check_arp_span_brackets(knots)
    assert res["rows"] == 30
    assert res["monotonic_bad"] == 0
    assert res["bracket_bad"] == 0


def test_arp_pool_range_steps_matches_all_128_rows() -> None:
    params = v.parse_range_steps_params()
    assert params == (8, 12, 4)
    res = v.check_arp_range_steps(params)
    assert res["rows"] == 128
    assert res["bad"] == 0


def test_p_type_factors_parse() -> None:
    factors, super_lp24 = v.parse_p_type_factors()
    assert set(factors) == {"Lp12", "BandPass", "Lp24", "HighPass", "Ladder24"}
    assert all(val > 0.0 for val in factors.values())
    assert super_lp24 > 0.0


def test_synth_morph_fields_evidence() -> None:
    assert all(v.parse_morph_write_formulas().values())

    pos = v.check_res_position()
    assert pos["rows"] == 6
    assert pos["bad"] == 0

    rec = v.check_res_recall()
    assert rec["rows"] == 111
    assert rec["bad"] == 0

    mlaw = v.check_res_morph_law()
    assert mlaw["rows"] == 165
    assert mlaw["bad"] == 0

    osc = v.check_osc_env_morph()
    assert osc["rows"] == 27
    assert osc["bad_disp"] == 0
    assert osc["wheel_rows"] == 14
    assert osc["bad_wheel_dsp"] == 0
    assert osc["at_divergent"] == 6

    arp = v.check_arp_range_morph()
    assert arp["round_bad"] == 0
    assert arp["csv_rows"] >= 2


def test_negative_mutations_fail(tmp_path: Path) -> None:
    # 1. Mutate a SPAN_KNOTS value so it falls outside its ARM bracket.
    arp_src = v.ARP_POOL_RS.read_text(encoding="utf-8")
    bad_knots_src = arp_src.replace("(47.0, 28.0)", "(47.0, 12.0)")
    bad_arp = tmp_path / "arp_pool_bad_knots.rs"
    bad_arp.write_text(bad_knots_src, encoding="utf-8")
    assert v.check_arp_span_brackets(v.parse_span_knots(bad_arp))["bracket_bad"] > 0

    # 2. Mutate range_steps divisor so arp-range-span.csv fails.
    bad_steps_src = arp_src.replace("u16 / 8).min(12)", "u16 / 7).min(12)")
    bad_steps = tmp_path / "arp_pool_bad_steps.rs"
    bad_steps.write_text(bad_steps_src, encoding="utf-8")
    assert v.check_arp_range_steps(v.parse_range_steps_params(bad_steps))["bad"] > 0

    # 3. Mutate synth_morph_fields.rs slot 5 and slot 6 formulas.
    morph_src = v.MORPH_FIELDS_RS.read_text(encoding="utf-8")
    bad_morph_5 = tmp_path / "morph_bad5.rs"
    bad_morph_5.write_text(morph_src.replace("norm * 2.0 - 1.0", "norm * 2.0"), encoding="utf-8")
    with pytest.raises(ValueError, match="slot5=False"):
        v.parse_morph_write_formulas(bad_morph_5)

    bad_morph_6 = tmp_path / "morph_bad6.rs"
    bad_morph_6.write_text(morph_src.replace(".round() as u8", ".floor() as u8"), encoding="utf-8")
    with pytest.raises(ValueError, match="slot6=False"):
        v.parse_morph_write_formulas(bad_morph_6)


def test_missing_code_flag_exits_nonzero(tmp_path: Path) -> None:
    missing = tmp_path / "does_not_exist.bin"
    assert v.main(["--code", str(missing)]) == 2
