"""Tests for `tools/verify_mod1_dynamic.py`."""

from __future__ import annotations

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import verify_mod1_dynamic as mod


def test_hex_to_f32_decodes_known_words() -> None:
    assert mod.hex_to_f32("0x3f800000") == 1.0
    assert math.isclose(mod.hex_to_f32("0x3f7d70a4"), 0.99, rel_tol=1e-6)
    assert math.isclose(mod.hex_to_f32("0x3f000000"), 0.5, rel_tol=1e-7)


def test_pole_tau_ms_matches_exact_formula() -> None:
    # c[-9] = 0.99 at 24 kHz => ~4.15 ms
    tau = mod.pole_tau_ms(0.99, 24_000.0)
    assert math.isclose(tau, 4.1458, rel_tol=1e-3)


def test_load_rust_constants_finds_expected_symbols() -> None:
    consts = mod.load_rust_constants()
    assert consts["AWAH_ATTACK_S"] == "0.005"
    assert consts["AWAH_RELEASE_S"] == "0.12"
    assert consts["PUMP_ATTACK_S"] == "0.004"
    assert consts["PUMP_PED_ON"] == "64.0 / 127.0"
    assert consts["PUMP_PED_OFF"] == "PUMP_PED_ON"


def test_build_comparisons_reports_measured_divergences() -> None:
    items = {c.name: c for c in mod.build_comparisons()}
    # PUMP_ATTACK_S (4.0 ms) is within 5% of c[-9] one-pole tau (~4.15 ms) but differs in shape.
    pump = items["PUMP_ATTACK_S (vs c[-9] tau)"]
    assert abs(pump.rel_error_pct) < 5.0
    # AWAH_RELEASE_S (120 ms) is within 10% of type 6 (~112.6 ms) and far from type 7 (~85.3 ms).
    t6_rel = items["AWAH_RELEASE_S (vs type 6 c[-22])"]
    t7_rel = items["AWAH_RELEASE_S (vs type 7 c[-22])"]
    assert abs(t6_rel.rel_error_pct) < 10.0
    assert abs(t7_rel.rel_error_pct) > 30.0
    # AWAH_SENS_SPAN (100x) diverges sharply from firmware c[-20] (~3.94x).
    sens = items["AWAH_SENS_SPAN (10^2 vs c[-20])"]
    assert sens.fw_value < 5.0
    assert sens.rust_value == 100.0


def test_main_exits_zero(capsys) -> None:
    assert mod.main() == 0
    out = capsys.readouterr().out
    assert "Promoted to VERIFIED: 0" in out
    assert "render_opts_reverb.rs: 7 ASSUMED" in out
