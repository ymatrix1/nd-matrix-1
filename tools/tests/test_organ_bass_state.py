"""Unit tests for tools/organ_bass_state.py (state rules; no ARM harness)."""

from __future__ import annotations

from pathlib import Path

import organ_bass_state as bs
import pytest


def test_phi_is_continuous_piecewise_linear_and_invertible() -> None:
    assert bs.phi(0.0) == 0.0
    assert abs(bs.phi(0.5) - 0.5) < 1e-12
    assert abs(bs.phi(1.0) - 0.75) < 1e-12
    assert abs(bs.phi(1.5) - 0.875) < 1e-12
    for s in (0.1, 0.49, 0.75, 1.2, 1.6):
        assert abs(bs.phi_inv(bs.phi(s)) - s) < 1e-9


def test_phi_bends_again_above_two_and_a_quarter_and_stops_at_511_512() -> None:
    assert abs(bs.phi(2.25) - 0.96875) < 1e-12
    assert abs(bs.phi(2.75) - 0.984375) < 1e-12
    assert abs(bs.phi(3.5) - 0.99609375) < 1e-12
    assert bs.phi(3.75) == bs.phi(10.0) == 511 / 512
    assert bs.phi_inv(511 / 512) == 3.75
    for s in (2.0, 2.4, 3.0, 3.6):
        assert abs(bs.phi_inv(bs.phi(s)) - s) < 1e-9


def test_window_index_maps_both_windows_and_the_gap() -> None:
    assert bs.window_index(0x951F1) == (1, 0)
    assert bs.window_index(0x95228) == (1, 55)
    assert bs.window_index(0x9522C) is None
    assert bs.window_index(0x95241) == (2, 0)
    assert bs.window_index(0x95285) is None


def test_key_rows_are_increments_over_the_previous_state() -> None:
    state: dict[tuple[int, int], float] = {(2, 3): 0.5}
    words = [(0x95244, bs.f32_bits(0.75)), (0xB44C9, bs.f32_bits(0.25)), (0x95116, 1)]
    rows, step, g = bs.key_rows(60, words, state, 0.0)
    assert rows == [(60, 2, 3, 0.25)]
    assert state[(2, 3)] == 0.75
    assert abs(step - 0.25) < 1e-6 and abs(g - 0.25) < 1e-6


def test_positions_drops_the_values_and_the_step_rows() -> None:
    lines = bs.positions(bs.csv_lines([(60, 1, 12, 0.5), (60, 2, 36, 0.25)], {60: 0.125}))
    assert lines == ["key,window,index", "60,1,12", "60,2,36"]


def test_verify_refuses_a_positions_file(tmp_path: Path) -> None:
    csv = tmp_path / "state.csv"
    csv.write_text("key,window,index\n60,1,12\n")
    with pytest.raises(SystemExit, match="without --positions"):
        bs.main(["verify", str(csv)])


def test_the_committed_tables_hold_positions_only() -> None:
    data = Path(__file__).resolve().parents[2] / "docs/research/data"
    for name, header in (
        ("bass-state.csv", "key,window,index"),
        ("bass-fw-keys.csv", "key,footage,window,index"),
    ):
        lines = (data / name).read_text().splitlines()
        assert lines[0] == header, name
        for line in lines[1:]:
            fields = line.split(",")
            assert len(fields) == len(header.split(",")) and all(v.isdigit() for v in fields), line
            assert fields[-2] != "0", line


def test_the_window_sizes_follow_the_processor_of_the_model():
    top = bs.W1_BASE + 60
    assert bs.window_index(top, 0) == (1, 60)
    assert bs.window_index(top, 5) is None
    assert bs.window_index(bs.W2_BASE + 79, 0) == (2, 79)
    assert bs.window_index(bs.W2_BASE + 68, 5) is None
