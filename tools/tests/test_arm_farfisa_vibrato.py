"""Tests of the pure parts of `arm_farfisa_vibrato`, without the firmware."""

from __future__ import annotations

import arm_farfisa_vibrato as fv
import organ_farfisa_ref as fr


def test_bit_zero_picks_the_rate_and_bit_one_the_depth() -> None:
    assert [fv.words(k, True)[fr.LFO_RATE] for k in range(4)] == list(fv.RATE_WORDS) * 2
    depths = [fv.words(k, True)[fr.LFO_DEPTH] for k in range(4)]
    assert depths == [fv.DEPTH_WORDS[0]] * 2 + [fv.DEPTH_WORDS[1]] * 2


def test_vibrato_off_sends_no_depth_and_keeps_the_rate() -> None:
    assert fv.words(3, False) == {fr.LFO_RATE: fv.RATE_WORDS[1], fr.LFO_DEPTH: 0}


def test_multipliers_swing_around_one_half_by_the_depth() -> None:
    light, deep = fv.multipliers(0, (1,))[0], fv.multipliers(2, (1,))[0]
    unit = 1 << 30
    # the LFO starts at its trough, so the first call bends down by about the depth
    assert abs((unit - light) / unit - fv.DEPTH_WORDS[0] / 2**31) < 1e-3
    assert abs((unit - deep) / unit - fv.DEPTH_WORDS[1] / 2**31) < 1e-3
