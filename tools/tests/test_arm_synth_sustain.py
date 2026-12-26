"""Tests of tools/arm_synth_sustain.py: the script language (no firmware)."""

import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import arm_synth_sustain as s  # noqa: E402


def test_parse_script_reads_names_and_steps():
    name, steps = s.parse_script("half=on:60:100:30,cc:64:64:30,off:60:0:60")
    assert name == "half"
    assert steps == [("on", 60, 100, 30), ("cc", 64, 64, 30), ("off", 60, 0, 60)]


def test_parse_script_rejects_an_unknown_step():
    with pytest.raises(ValueError):
        s.parse_script("x=bend:1:2:3")


def test_midi_bytes_of_the_three_kinds():
    assert s.midi("on", 60, 100) == b"\x90\x3c\x64"
    assert s.midi("off", 60, 9) == b"\x80\x3c\x00"
    assert s.midi("cc", 66, 127) == b"\xb0\x42\x7f"


def test_triple_needs_three_values():
    assert s.triple("1,0,1") == [1, 0, 1]
    with pytest.raises(ValueError):
        s.triple("1,0")


def test_parse_script_reads_a_sustped_edit_step():
    assert s.parse_script("x=sus:0:0:30")[1] == [("sus", 0, 0, 30)]


def test_pair_needs_two_values():
    assert s.pair("1,0") == [1, 0]
    with pytest.raises(ValueError):
        s.pair("1")
