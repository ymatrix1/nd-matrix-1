"""Tests of the pure helpers of `arm_piano_deemphasis.py` (no firmware needed)."""

import arm_piano_deemphasis as de


def test_rows_one_and_two_are_one_pole_low_passes():
    for row in (1, 2):
        words = de.expected_words(row)
        assert words is not None and words[1] == words[3] == 0
    assert de.expected_words(3) is None


def test_words_match_is_strict_except_for_the_unity_row_left_unsent():
    assert de.words_match([None] * 5, 0)
    assert not de.words_match([None] * 5, 1)
    assert de.words_match(de.expected_words(2), 2)
    assert not de.words_match(de.expected_words(1), 2)
