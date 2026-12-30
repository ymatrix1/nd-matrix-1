"""Unit tests for tools/check_b3_tables.py."""

from __future__ import annotations

import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))

import check_b3_tables as cbt  # noqa: E402


def test_committed_csv_checks_pass() -> None:
    wheels = cbt.parse_b3_wheels((cbt.ORGAN_DIR / "b3_wheels.rs").read_text(encoding="utf-8"))
    keys = cbt.parse_b3_keys((cbt.ORGAN_DIR / "b3_keys.rs").read_text(encoding="utf-8"))
    tail_db = cbt.parse_b3_tail((cbt.ORGAN_DIR / "b3_tail.rs").read_text(encoding="utf-8"))

    for res in (
        cbt.check_generator_csv(wheels, cbt.DATA_DIR / "b3-generator-gains.csv"),
        cbt.check_captured_wheels_csv(keys, cbt.DATA_DIR / "keydown-b3-wheels.csv"),
        cbt.check_key_weights_csv(keys, cbt.DATA_DIR / "b3-key-weights.csv"),
        cbt.check_tail_csv(tail_db, cbt.DATA_DIR / "b3-tail-gain.csv"),
    ):
        assert res.ok, f"{res.name}: {res.detail}"


def test_note_step_uses_ssfr_rounding() -> None:
    wheels = cbt.parse_b3_wheels((cbt.ORGAN_DIR / "b3_wheels.rs").read_text(encoding="utf-8"))
    assert cbt.note_step(wheels["phase_inc"], wheels["fine_word"], 60) == 51_275_456
    assert cbt.note_step(wheels["phase_inc"], wheels["fine_word"], 72) == 2 * 51_275_456


def test_check_pno_sram_against_synthetic_image() -> None:
    wheels = cbt.parse_b3_wheels((cbt.ORGAN_DIR / "b3_wheels.rs").read_text(encoding="utf-8"))
    buf = bytearray(4 * (cbt.FINE_WORD_DM + 16))
    for i, w in enumerate(wheels["phase_inc"]):
        struct.pack_into("<I", buf, 4 * (cbt.PHASE_INC_DM + i), w)
    struct.pack_into("<I", buf, 4 * cbt.FINE_WORD_DM, wheels["fine_word"])
    for amp_name, _, dm_base, _ in cbt.WHEEL_TABLE_DMS:
        amps, phs = wheels["harmonics"][amp_name]
        for i, v in enumerate(cbt.reconstruct_table(amps, phs)):
            struct.pack_into("<f", buf, 4 * (dm_base + i), v)

    results = cbt.check_pno_sram(wheels, bytes(buf))
    assert len(results) == 5
    assert all(r.ok for r in results), [(r.name, r.detail) for r in results]


def test_gen_weight_f32_formula() -> None:
    c = [0] * 103
    b = [0] * 103
    curve = [0] * 100
    c[24] = 180
    b[24] = 40
    curve[1] = 10
    got = cbt.gen_weight_f32(c, b, curve, 24, 1)
    want = ((0x7F00 - 400 + 0x80) * 180) / float(1 << 23)
    assert abs(got - want) < 1e-12


def test_wheel_gain_legacy_differs_only_on_13_wheels() -> None:
    keys = cbt.parse_b3_keys((cbt.ORGAN_DIR / "b3_keys.rs").read_text(encoding="utf-8"))
    assert len(keys["wheel_gain"]) == len(keys["wheel_gain_legacy"]) == 80
    diffs = {
        12 + i
        for i, (new, old) in enumerate(zip(keys["wheel_gain"], keys["wheel_gain_legacy"]))
        if new != old
    }
    assert diffs == cbt.KNOWN_HELD2_WHEELS | cbt.KNOWN_INTERP_DIVERGENT_WHEELS
    assert keys["wheel_gain"][91 - 12] == keys["wheel_gain_legacy"][91 - 12] == 0.6747
