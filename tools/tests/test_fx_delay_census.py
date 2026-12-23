"""Tests of tools/fx_delay_census.py (synthetic decoded programs)."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import fx_delay_census as dc  # noqa: E402


def block(on: bool, mode: int = 0, morph: float = 0.0) -> dict:
    return {"delay_enabled": on, "delay_mode": mode, "delay_rate_morph": {"wheel": morph}}


def views(organ=(0, 0), piano=(0, 0), synth=(0, 0)) -> dict:
    return {"organ": organ, "piano": piano, "synth": synth}


def test_layers_on_follows_the_section_and_the_mask():
    assert dc.layers_on((0, 3)) == []
    assert dc.layers_on((1, 0)) == ["a"]
    assert dc.layers_on((1, 6)) == ["b", "c"]


def test_only_the_blocks_of_layers_that_sound_count():
    piano = {"fx_a": block(True), "fx_b": block(True, 2)}
    got = dc.delays({"piano": piano}, views(piano=(1, 2)), ("piano",))
    assert [b["delay_mode"] for b in got] == [2], "layer A is off"
    assert dc.delays({"piano": piano}, views(piano=(0, 3)), ("piano",)) == [], "section off"
    organ = {"fx": block(True)}
    assert dc.delays({"organ": organ}, views(organ=(0, 1)), ("organ",)) == []
    assert len(dc.delays({"organ": organ}, views(organ=(1, 2)), ("organ",))) == 1


def test_census_counts_modes_and_digital_morphs():
    programs = [
        ({"piano": {"fx_a": block(True, 2), "fx_b": block(True, 1, 0.5)}}, views(piano=(1, 3))),
        ({"synth": {"fx_a": block(True, 3, 0.5)}}, views(synth=(1, 1))),
        ({"piano": {"fx_a": block(False)}}, views(piano=(1, 1))),
        ({"organ": {"fx": block(True)}}, views(organ=(1, 1))),
    ]
    got = dc.census(programs, ("piano", "synth"))
    assert got == {"on": 2, "analog": 2, "digital": 1, "digital_time_morph": 1}
    assert dc.census(programs, ("organ",))["on"] == 1
