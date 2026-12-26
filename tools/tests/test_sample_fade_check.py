import json
import struct

import pytest
import sample_fade_check as sfa


def hexword(value: float) -> str:
    return struct.pack(">f", value).hex()


def output(value: float, writes: int) -> str:
    text = f"probe sy:0x92439+1: peak 1.0, last [{hexword(value)}]\n"
    return text + f"  core pc {sfa.ROUTINE_PC:#x}: {writes} writes to 2 addresses\n"


def test_a_reading_counts_one_pass_for_two_writes():
    assert sfa.reading(output(0.5, 12)) == (0.5, 6)
    assert sfa.reading(f"probe sy:x, last [{hexword(0.5)}]")[1] == 0
    with pytest.raises(RuntimeError):
        sfa.reading("nothing")


def test_the_word_goes_down_by_the_step_to_the_floor():
    assert sfa.expected(1, True) == pytest.approx(0.953923, abs=1e-6)
    assert sfa.expected(40, True) == sfa.STEP
    assert sfa.expected(3, False) == sfa.STEP


def test_the_verdict_names_a_word_off_the_rule():
    fading = [(1.0 - 6 * sfa.STEP, 6), (sfa.STEP, 40)]
    assert sfa.verdict(fading, True) == "ok"
    assert sfa.verdict(fading, False).startswith("NOT")
    assert sfa.verdict([(sfa.STEP, 0)], False).startswith("skipped")


def test_each_dynamics_value_is_held_to_its_rule(tmp_path, monkeypatch, capsys):
    sample, program = tmp_path / "a.nsmp4", tmp_path / "a.ns4p"
    sample.write_bytes(bytes(0x3C))
    program.write_bytes(bytes(1024))
    keys = [{"default": [{"layer": "a"}]}]
    case = {"slug": "A", "sample": str(sample), "program": str(program), "keys": keys, "samples": 1}
    cases = tmp_path / "cases.jsonl"
    cases.write_text(json.dumps(case) + "\n")
    calls = []

    def fake(binary, lle_dir, case, program, ticks):
        calls.append(ticks)
        fades = len(calls) > 6  # the third and fourth values
        return sfa.expected(6, fades), 6

    monkeypatch.setattr(sfa, "run", fake)
    assert sfa.main([str(cases), str(tmp_path), "--slug", "A"]) == 0
    assert "kSmpDynamic 3" in capsys.readouterr().out
