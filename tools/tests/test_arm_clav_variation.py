"""Tests of the pure helpers of `arm_clav_variation.py` (no firmware needed)."""

import arm_clav_variation as cv
import pytest


def test_variation_bit_positions_follow_the_layer_blocks():
    assert cv.variation_bit("a") == (48 + 180) * 8 + 130
    assert cv.variation_bit("b") == (48 + 180) * 8 + 226


@pytest.mark.parametrize("layer", ["a", "b"])
def test_set_variation_changes_only_its_two_bits(layer):
    program = bytes([0x5A]) * 868
    for value in range(4):
        out = cv.set_variation(program, layer, value)
        assert cv.get_variation(out, layer) == value
        changed = int.from_bytes(out, "big") ^ int.from_bytes(program, "big")
        first = cv.variation_bit(layer)
        assert changed & ~(0b11 << (len(program) * 8 - first - 2)) == 0


def test_set_variation_rejects_values_outside_two_bits():
    with pytest.raises(ValueError):
        cv.set_variation(bytes(868), "a", 4)


def test_compare_reports_identical_and_different_streams():
    a = {"streams": {"note": ["x", "y"], "recall": [1]}}
    b = {"streams": {"note": ["x", "z"], "recall": [1]}}
    assert cv.compare(a, b) == [
        "note: 2 / 2 items, DIFFERS at 1: y != z",
        "recall: 1 / 1 items, identical",
    ]
    assert cv.first_difference([1], [1, 2]) == (1, None, 2)


def test_an_empty_stream_is_not_reported_as_identical():
    a = {"streams": {"setup": [], "note": ["x"]}}
    assert cv.compare(a, a) == [
        "note: 1 / 1 items, identical",
        "setup: 0 / 0 items, EMPTY, nothing compared",
    ]
    assert cv.empty_streams(a, a) == ["setup"]
