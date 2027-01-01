"""Tests of the LFO destination word reader (no firmware needed)."""

from __future__ import annotations

from pathlib import Path

import lle_lfo_dest as t
import pytest


def program() -> dict:
    layer = {"osc_mode": "Analog", "enabled": True}
    return {"x": {"layer_a": dict(layer), "layer_b": dict(layer), "layer_c": dict(layer)}}


def test_edit_leaves_one_plain_layer_with_the_wanted_lfo():
    synth = t.find_synth(t.edit(program(), "OscPitch", "Square"))
    assert synth["layer_a"]["lfo_dest"] == "OscPitch"
    assert synth["layer_a"]["lfo_shape"] == "Square"
    assert synth["layer_a"]["filter_on"] is False
    assert not synth["layer_b"]["enabled"] and not synth["layer_c"]["enabled"]
    with pytest.raises(ValueError):
        t.edit({}, "OscPitch", "Square")


def test_probe_lines_become_one_csv_row():
    out = "\n".join(
        f"probe pno2:{a}+1: peak 0, last [{w}]"
        for a, w in (("0xc13a9", "3f800000"), ("0xc13a6", "0012539e"), ("0xe02ea", "04555520 0"))
    )
    words = t.probed("boot\n" + out)
    assert t.row("OscPitch", "SawDown", words) == "OscPitch,SawDown,3f800000,12539e,04555520"


def test_the_command_probes_the_three_words():
    cmd = t.command(Path("engine"), Path("world"))
    assert cmd.count("--probe") == 3 and "pno2:0xc13a9:1" in cmd
