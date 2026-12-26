"""Tests of tools/arm_pedal_cases.py: the case tables and formatting (no firmware)."""

import sys
from collections import namedtuple
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import arm_pedal_cases as p  # noqa: E402

Msg = namedtuple("Msg", "core dm_word word2")


def test_every_group_uses_events_the_player_knows():
    for variants, sequences in p.GROUPS.values():
        assert variants
        for steps in sequences.values():
            assert {s[0] for s in steps} <= {"on", "off", "sus", "sos", "edit", "wait"}


def test_patched_sets_the_voice_mode_bits():
    out = p.patched(bytes(868), "poly", 1, 0, 0)
    assert out != bytes(868) and len(out) == 868


def test_words_of_keeps_only_key_words():
    msgs = [Msg(2, 0xC1DCC, 0x0B00E200), Msg(2, 0xE02E8, 0)]
    assert p.words_of(msgs) == ["2." + p.vm.decode_key_word(0xC1DCC, 0x0B00E200).text()]


def test_format_line_joins_the_steps():
    assert p.format_line([(("on", 60, 90), ["x"]), (("off", 60), [])]) == "on60[x]  off60[]"
