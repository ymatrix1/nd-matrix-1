"""Unit tests for tools/arm_pan_mode.py (the pure parts; no firmware needed)."""

import struct

import arm_pan_mode as pm
import pytest


def test_the_popup_value_is_the_stored_pan_over_six():
    assert [pm.pan_of(shown) for _, shown in pm.CASES] == [-60.0, 0.0, 60.0]


def test_the_gains_are_unity_at_the_centre_and_one_sided_at_the_ends():
    assert pm.gains(0) == (1.0, 1.0)
    assert pm.gains(-60) == (pytest.approx(4 / 3), 0.0)
    assert pm.gains(60) == (0.0, pytest.approx(4 / 3))


def test_a_dsp_word_reads_as_a_float():
    assert pm.f32(struct.unpack("<I", struct.pack("<f", 1.0))[0]) == 1.0
