"""Tests for the DSP message comparison of String Res."""

from __future__ import annotations

import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import arm_piano_string_res_dsp as tool


def test_split_and_differences_name_only_the_chip_that_changed():
    on = tool.split([("PNO", 0, 1, 2), ("SMP", 0, 0x92534, 1), ("SMP", 0, 0x92535, 1)])
    off = tool.split([("PNO", 0, 1, 2), ("SMP", 0, 0x92534, 1)])
    assert tool.differences(on, off) == {"SMP": (1, 0)}


def test_outside_voices_reports_only_words_that_are_not_per_voice():
    on = Counter({(0, 0x92534, 1): 1, (0, 0xC0502, 1): 1, (0, 0x900000, 1): 1})
    off = Counter({(0, 0x930C4, 0): 1, (0, 0x900000, 2): 1})
    assert tool.outside_voices(on, off) == [0x900000]
