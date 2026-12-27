"""Unit tests for tools/arm_program_focus.py (bit decode and checks; no firmware)."""

from __future__ import annotations

import json
import zipfile

import arm_program_focus as apf
import arm_program_load as apl
import arm_program_routing as apr
from test_arm_program_routing import put


def program(org_mask: int = 1, syn_mask: int = 1, focus: tuple = (0, 0, 0, 0)) -> bytes:
    """A `.ns4p` with scene I layer masks and `(organ I, organ II, synth I, synth II)` focus."""
    payload = bytearray(820)
    put(payload, apr.ORGAN * 8 + 9, 2, org_mask)
    put(payload, apr.SYNTH * 8 + 10, 3, syn_mask)
    put(payload, apr.ORGAN * 8 + 8, 1, focus[0])
    put(payload, apr.ORGAN * 8 + 11, 1, focus[1])
    put(payload, apr.SYNTH * 8 + 8, 2, focus[2])
    put(payload, apr.SYNTH * 8 + 13, 2, focus[3])
    return bytes(48) + bytes(payload)


def recalled(table: dict, view: dict) -> dict:
    return {"table": table, "view": view}


def test_focus_bits_and_the_table_words():
    data = program(3, 7, (1, 0, 2, 1))
    assert apf.focus_bits(data[48:]) == {"organ": [1, 0], "piano": [0, 0], "synth": [2, 1]}
    words = {"organ": [0] * 9}
    words["organ"][apl.VIEW + 2] = 1
    words["organ"][apl.SCENE_A + 2] = 1
    assert apf.table_focus(words) == {"organ": [1, 0]}
    assert apf.view_focus(words) == {"organ": 1}


def test_a_focus_on_a_layer_that_is_off_moves_to_the_lowest_layer_on():
    assert apf.live_focus(1, 0b11) == 1
    assert apf.live_focus(0, 0b11) == 0
    assert apf.live_focus(1, 0b01) == 0
    assert apf.live_focus(2, 0b010) == 1
    assert apf.live_focus(1, 0) == 0
    assert apf.expected_view(program(1, 6, (1, 0, 0, 0))[48:]) == {
        "organ": 0,
        "piano": 0,
        "synth": 1,
    }


def test_check_compares_both_scenes_and_the_view():
    files = {"Bank A/X": program(3, 1, (1, 0, 2, 0))}
    table = {"organ": [1, 0], "piano": [0, 0], "synth": [2, 0]}
    view = {"organ": 1, "piano": 0, "synth": 0}
    assert apf.check(files, {"Bank A/X": recalled(table, view)}) == []
    bad = recalled({**table, "synth": [1, 0]}, {**view, "organ": 0})
    assert len(apf.check(files, {"Bank A/X": bad})) == 2


def test_programs_census_and_main(tmp_path, capsys):
    backup = tmp_path / "b.ns4b"
    with zipfile.ZipFile(backup, "w") as z:
        z.writestr("Program/Bank A/X.ns4p", program(3, 1, (1, 0, 0, 0)))
        z.writestr("Other/readme.txt", "x")
    files = apf.programs(backup)
    assert list(files) == ["Bank A/X"]
    assert apf.census(files)["organ I"] == {"3/1": 1}
    assert apf.main(["decode", str(backup)]) == 0
    results = tmp_path / "r.json"
    table = {"organ": [1, 0], "piano": [0, 0], "synth": [0, 0]}
    view = {"organ": 1, "piano": 0, "synth": 0}
    results.write_text(json.dumps({"Bank A/X": recalled(table, view)}))
    assert apf.main(["check", str(backup), str(results)]) == 0
    assert "1 programs, 0 mismatches" in capsys.readouterr().out
