"""Tests for the LFO reset probe (no firmware needed)."""

import arm_lfo_reset as lr


def test_phase_words_name_layer_and_lane():
    assert lr.phase_word(0xB00FE) == ("A", 0)
    assert lr.phase_word(0xB00FF) == ("A", 1)
    assert lr.phase_word(0xB0103) == ("C", 1)
    assert lr.phase_word(0xB00FD) is None and lr.phase_word(0xB0104) is None


def test_writes_are_listed_once_and_other_words_dropped():
    writes = [(0xB00FE, 0x4000_0000), (0xB00E6, 1), (0xB00FE, 0x4000_0000)]
    assert lr.format_writes(writes) == "A0=0x40000000"
    assert lr.format_writes([(0xB00E6, 1)]) == "none"


def test_the_same_address_on_another_dsp_is_not_an_lfo_write():
    from types import SimpleNamespace as Msg

    messages = [
        Msg(chip="PNO", core=1, dm_word=0xB00FE, word2=1),
        Msg(chip="PNO", core=2, dm_word=0xB00FE, word2=2),
        Msg(chip="ORG", core=1, dm_word=0xB00FE, word2=3),
    ]
    assert lr.lfo_core_writes(messages) == [(0xB00FE, 1)]
