"""Tests for tools/verify_synth_perf_tables.py."""

from __future__ import annotations

import math
import struct
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import verify_synth_perf_tables as vst


def test_committed_data_checks_all_pass() -> None:
    results = vst.run_all(code_path=None)
    assert len(results) == 5
    for r in results:
        assert r.passed, f"{r.name} failed: {r.detail}"


def test_unison_gain_matches_inv_sqrt2_and_unit_norm_weights() -> None:
    res = vst.check_unison_gain_from_p_words()
    assert res.passed
    assert res.max_error < 1e-6


def test_unison_pan_setting1_analog_rows_match() -> None:
    res = vst.check_unison_pan_setting1()
    assert res.passed
    assert res.max_error < 0.002


def test_dual_gates_arm_single_chord_two_thirds_duty() -> None:
    res = vst.check_dual_gates_arm()
    assert res.passed
    assert res.max_error < 0.01


def test_arp_grid_csv_matches_expected_divisions() -> None:
    res = vst.check_arp_grid_csv()
    assert res.passed
    assert res.max_error < 1e-3


def test_synthetic_fw_unison_voice_count() -> None:
    size = vst.UNISON_TABLE_OFFSET + 64
    buf = bytearray(size)
    rows = [
        (1.001156, 0.998845, 1.0, 1.0),
        (1.002313, 0.997692, 0.999236, 1.000770),
        (1.003472, 0.996540, 0.998845, 1.001156),
    ]
    for i, vals in enumerate(rows):
        struct.pack_into("<4f", buf, vst.UNISON_TABLE_OFFSET + 16 * i, *vals)
    res = vst.check_unison_voice_count_fw(bytes(buf))
    assert res.passed
    assert res.max_error == 0.0


def test_synthetic_fw_lfo_pitch_table() -> None:
    rs_vals = vst.parse_lfo_pitch_from_rs()
    assert len(rs_vals) == 128
    buf = bytearray(vst.LFO_PITCH_OFFSET + 128 * 4)
    struct.pack_into("<128f", buf, vst.LFO_PITCH_OFFSET, *rs_vals)
    res = vst.check_lfo_pitch_table_fw(bytes(buf))
    assert res.passed
    assert res.max_error < 1e-6


def test_parse_lfo_pitch_monotonic_endpoints() -> None:
    vals = vst.parse_lfo_pitch_from_rs()
    assert vals[0] == 0.0
    assert vals[127] == 48.0
    assert all(a <= b for a, b in zip(vals, vals[1:]))
    assert math.isclose(vals[27], 1.0, abs_tol=1e-3)


@pytest.mark.parametrize(
    ("source", "old", "new"),
    [
        (vst.SYNTH_TABLES_RS, "[usize; 4] = [0, 2, 4, 4]", "[usize; 4] = [0, 2, 2, 4]"),
        (vst.SYNTH_TABLES_RS, "(2.0 / count as f32)", "(1.0 / count as f32)"),
        (vst.SYNTH_TABLES_RS, "v(0x3f7f_b44e, false), // -2.00", "v(0x3f7f_b44e, true), // -2.00"),
        (vst.ARP_GATE_RS, "E_FRACTION: f32 = 2.0 / 3.0", "E_FRACTION: f32 = 1.0 / 2.0"),
    ],
)
def test_a_changed_rust_constant_fails(tmp_path: Path, source: Path, old: str, new: str) -> None:
    text = source.read_text(encoding="utf-8")
    assert old in text
    mutated = tmp_path / source.name
    mutated.write_text(text.replace(old, new, 1), encoding="utf-8")
    paths = {"tables_rs": vst.SYNTH_TABLES_RS, "gate_rs": vst.ARP_GATE_RS}
    paths["tables_rs" if source == vst.SYNTH_TABLES_RS else "gate_rs"] = mutated
    assert not vst.check_rust_unison_and_gate(**paths).passed
