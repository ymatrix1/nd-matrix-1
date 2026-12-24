"""Unit tests of `tools/sample_dyn_check.py` (synthetic chunks, no vendor data)."""

import pytest
import sample_dyn_check as sdc


def test_a_run_without_a_probe_is_refused():
    line = "probe pno2:{}: peak 1, last [{}]\n"
    words = {"0xc15bb+1": "f", "0xe06e9+8": "a b", "0xc10b4+1": "c", "0xc2723+1": "d"}
    stdout = "".join(line.format(at, last) for at, last in words.items())
    assert sdc.probed(stdout) == {"flag": "f", "sample": "a b", "amp": "c", "filter": "d"}
    with pytest.raises(RuntimeError, match="filter"):
        sdc.probed(stdout.rsplit("probe", 1)[0])


def runs():
    out = {}
    for value in sdc.VALUES:
        no_dyn = value in sdc.NO_DYN
        for velocity, amp in zip(sdc.VELOCITIES, ("soft", "hard"), strict=True):
            sample = "hard" if no_dyn else amp
            out[value, velocity] = {
                "flag": sdc.FLAG[no_dyn],
                "sample": sample,
                "amp": amp,
                "filter": amp,
            }
    return out


def test_the_rule_holds_for_the_four_values():
    assert sdc.problems(runs()) == [] and sdc.exercised(runs())


@pytest.mark.parametrize(
    ("key", "name", "word", "reported"),
    [
        ((3, 30), "flag", "7fffffff", "value 3: No Dyn word 7fffffff"),
        ((2, 30), "sample", "soft", "value 2: sample fields"),
        ((3, 30), "sample", "hard", "value 3: sample fields"),
        ((1, 30), "amp", "hard", "value 1: amp velocity"),
        ((2, 127), "filter", "soft", "value 2: filter velocity"),
    ],
)
def test_a_departure_is_reported(key, name, word, reported):
    changed = runs()
    changed[key][name] = word
    assert sdc.problems(changed) == [reported]


def test_a_program_without_velocity_is_not_exercised():
    flat = runs()
    flat[0, 30]["amp"] = flat[0, 127]["amp"]
    assert not sdc.exercised(flat)


@pytest.mark.parametrize(
    ("verdicts", "status"),
    [([], 1), (["skipped, flat"], 1), (["ok;"], 0), (["ok;", "skipped, flat"], 0)],
)
def test_a_run_that_checks_nothing_fails(tmp_path, monkeypatch, verdicts, status):
    cases = tmp_path / "cases.jsonl"
    cases.write_text("".join(f'{{"slug": "s", "verdict": "{v}"}}\n' for v in verdicts))
    monkeypatch.setattr(sdc.slc, "single_layer", lambda case: True)
    monkeypatch.setattr(sdc, "check", lambda binary, lle_dir, case: f"s: {case['verdict']}")
    monkeypatch.setattr(sdc.sfc, "FIELDS", {})
    assert sdc.main([str(cases), str(tmp_path)]) == status
