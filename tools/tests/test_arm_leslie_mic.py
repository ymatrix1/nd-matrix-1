"""Tests for tools/arm_leslie_mic.py: the value cell and the write filter on synthetic messages."""

from types import SimpleNamespace

import arm_leslie_mic as alm


def test_the_value_cell_is_q16():
    assert alm.cell(0) == 0
    assert alm.cell(1) == 0x10000


def test_only_the_processor_words_are_kept_and_speed_words_are_dropped():
    msgs = [
        SimpleNamespace(dm_word=0xB2F8A, word2=0x3F800000),
        SimpleNamespace(dm_word=0xB2F25, word2=0x22B00),
        SimpleNamespace(dm_word=0x1000, word2=1),
    ]
    assert alm.leslie_writes(msgs) == {0xB2F8A: 1.0}
