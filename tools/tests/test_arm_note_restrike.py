"""Tests for `tools/arm_note_restrike.py` that need no firmware."""

import arm_note_restrike as nr
import pytest


def test_repeated_sequence_has_one_release_after_two_note_ons():
    assert [e[0] for e in nr.SEQUENCES["repeated"][:3]] == ["on", "on", "off"]


def test_format_event():
    assert nr.format_event(("on", 60, 90), ["PNO2.v0:0b"], 3) == "on60@90 [PNO2.v0:0b] other=3"
    assert nr.format_event(("off", 60), [], 0) == "off60 [] other=0"


def test_words_needs_a_program():
    with pytest.raises(SystemExit):
        nr.main(["words", "code.bin", "sram.bin"])
