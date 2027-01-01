"""Unit tests for `tools/verify_control_mix.py`."""

from __future__ import annotations

import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
sys.path.insert(0, str(ROOT / "tools"))

import verify_control_mix as vcm  # noqa: E402

DATA_DIR = ROOT / "docs" / "research" / "data"


def test_swell_addr_table_finds_contiguous_words() -> None:
    blob = bytearray(64)
    struct.pack_into("<5I", blob, 12, vcm.SWELL_FULL_WORD, *vcm.SWELL_TABLE)
    struct.pack_into("<4I", blob, 40, *vcm.SWELL_TABLE)
    res = vcm.check_swell_addr_table(bytes(blob))
    assert res["count"] == 2
    assert res["offsets"] == ["0x10", "0x28"]
    assert res["preceded_by_full_word"] == [True, False]


def test_volume_and_swell_helpers_match_endpoints() -> None:
    assert vcm.volume_taper(0) == 0.0
    assert vcm.volume_taper(127) == 1.0
    assert vcm.swell_word(0) == 0.0
    assert vcm.swell_word(127) == 0x7FFFFF / 8_388_608.0
    assert abs(vcm.b3_swell_gain(0.0) - vcm.B3_SWELL_BLEED) < 1e-9
    assert abs(vcm.b3_swell_gain(1.0) - 1.0) < 1e-9


def test_volume_taper_matches_controller_csv() -> None:
    res = vcm.check_volume_taper_csv(DATA_DIR / "native-vs-lle-controllers.csv")
    assert res["rows"] == 18
    assert res["max_abs_db"] < 1.7


def test_organ_swell_matches_controller_csv() -> None:
    res = vcm.check_organ_swell_csv(DATA_DIR / "native-vs-lle-controllers.csv")
    assert res["vox_rows"] == 3
    assert res["vox_max_abs_db"] < 0.1
    assert res["b3_rows"] == 3
    assert res["b3_max_abs_db"] < 0.6


def test_synth_bend_csv_refutes_floor_linear_and_matches_pstick_law() -> None:
    res = vcm.check_bend_cents_vs_synth_csv(DATA_DIR / "pstick-synth-bend.csv")
    assert res["ranges"] == 10
    assert res["total_rows"] == 140
    by_range = {int(item["semitones"]): item for item in res["per_range"]}
    # Floor-linear diverges even on R=1 and R=2, and badly on R>=3 and negative ranges.
    assert by_range[1]["max_floor_linear_err_cents"] > 0.9
    assert by_range[2]["max_floor_linear_err_cents"] > 0.9
    assert by_range[12]["max_floor_linear_err_cents"] > 200.0
    assert by_range[-24]["max_floor_linear_err_cents"] > 4000.0
    # `pstick::synth_bend_semitones` matches every single row within 0.001 cents.
    for item in res["per_range"]:
        assert item["max_synth_law_err_cents"] < 0.001


def test_main_passes_and_fails_on_a_missing_table(tmp_path: Path) -> None:
    assert vcm.main([]) == 0
    code = tmp_path / "bank0.bin"
    code.write_bytes(bytes(64))
    assert vcm.main(["--code", str(code)]) == 1


def test_a_changed_rust_bleed_fails_the_b3_bound(tmp_path: Path, monkeypatch) -> None:
    src = vcm.CONTROL_LAWS_RS.read_text(encoding="utf-8")
    decl = "const B3_SWELL_BLEED: f32 = 0.091_031;"
    assert decl in src
    mutated = tmp_path / "control_laws.rs"
    mutated.write_text(src.replace(decl, "const B3_SWELL_BLEED: f32 = 0.5;"), encoding="utf-8")
    bleed = vcm.load_rust_constants(control_laws=mutated)["B3_SWELL_BLEED"]
    assert bleed == 0.5
    monkeypatch.setattr(vcm, "B3_SWELL_BLEED", bleed)
    assert vcm.main([]) == 1
