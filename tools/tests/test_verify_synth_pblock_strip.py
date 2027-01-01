"""Tests for ``tools/verify_synth_pblock_strip.py``."""

from __future__ import annotations

import os
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
sys.path.insert(0, str(ROOT / "tools"))

import testskip  # noqa: E402
import verify_synth_pblock_strip as ver  # noqa: E402


def _find_bank0_code() -> Path | None:
    env = os.environ.get("NS4_BANK0_CODE")
    if env and Path(env).is_file():
        return Path(env)
    local = ROOT / "target" / "fw_unpacked" / "bank0_CODE.bin"
    return local if local.is_file() else None


def test_env_rate_bounds_match_strip_map_constants() -> None:
    res = ver.check_env_rate_bounds()
    assert res["ok"] is True
    assert res["count"] == 129
    assert abs(res["atk_lo_s"] - 0.0005) < 2e-5
    assert abs(res["atk_hi_s"] - 46.0) < 1.0
    assert abs(res["dcy_tau_lo_s"] - 0.00067) < 5e-5
    assert abs(res["dcy_tau_hi_s"] - 9.2) < 0.3
    assert abs(res["exact_decay_fraction"] - 0.217147) < 1e-5
    assert abs(res["decay_fraction_delta"] - (-0.037147)) < 1e-5


def test_p_block_partner_weights_are_frequently_nonzero() -> None:
    res = ver.check_p_block_partner_weights()
    assert res["ok"] is True
    assert res["total"] == 370
    assert res["p14_nz"] == 291
    assert res["p10_nz"] == 111
    assert res["a0_total"] == 74
    assert res["a0_p14_nz"] == 74
    assert res["a0_p10_nz"] == 11


def test_strip_cutoff_ramp_matches_org_core2_image() -> None:
    code_path = _find_bank0_code()
    if code_path is None:
        testskip.skip("needs OS v1.66 bank0_CODE.bin")
    res = ver.check_strip_cutoff_ramp(code_path.read_bytes())
    assert res["ok"] is True
    assert res["count"] == 156
    assert res["clamp_ok"] is True
    assert res["val_neg46"] == 0.0
    assert res["max_err"] <= 1.1e-6
    assert res["ols_max_err"] <= 1.0e-7


def test_main_runs_with_missing_bank0_code(tmp_path: Path) -> None:
    missing = tmp_path / "nonexistent_bank0_CODE.bin"
    assert ver.main(["--bank0-code", str(missing)]) == 0


def test_constants_are_read_from_the_rust_source(tmp_path: Path) -> None:
    src = tmp_path / "x.rs"
    src.write_text("pub const R_BASE: f64 = 0.5;\n", encoding="utf-8")
    assert ver.rust_const("R_BASE", src) == 0.5
    assert ver.R_BASE == ver.rust_const("R_BASE")


def test_changed_p_word_counts_fail(tmp_path: Path) -> None:
    csv_path = tmp_path / "p.csv"
    csv_path.write_text("type,a,b,p_index,value\n0,0,0,-14,1.0\n", encoding="utf-8")
    assert ver.check_p_block_partner_weights(csv_path)["ok"] is False
