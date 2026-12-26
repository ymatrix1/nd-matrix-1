"""Tests of the pure helpers of `arm_piano_soft_stroke.py` (no firmware needed)."""

import struct

import arm_piano_soft_stroke as ss


def test_raised_position_matches_the_positions_the_arm_held():
    for t, raised in [(200, 200), (137, 137), (78, 79), (54, 67), (27, 54), (0, 40)]:
        assert ss.raised_position(t, 40) == raised
    assert ss.raised_position(78, 0) == 78


def test_position_words_read_eleven_words_at_the_table():
    base = ss.POSITION_WORDS
    code = struct.pack("<11i", *range(11))
    assert ss.position_words(code, base) == list(range(11))
