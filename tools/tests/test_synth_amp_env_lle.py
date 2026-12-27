from pathlib import Path

import pytest
import synth_amp_env_lle as t


def test_command_releases_only_release_rows():
    held = t.command(Path("r"), Path("w"), 20, 1580, False)
    assert "--note-off" not in held and "1500:60:20" in held
    assert held[held.index("--ticks") + 1] == "1580"
    assert "--note-off" in t.command(Path("r"), Path("w"), 100, 3200, True)


def test_words_reads_both_probes_and_reports_a_missing_one():
    text = (
        "probe pno2:0xc1174+1: peak 1, last [3f800000]\n"
        "probe pno2:0xc10b4+1: peak 1, last [3f000000]\n"
    )
    assert t.words(text) == (1.0, 0.5)
    with pytest.raises(RuntimeError, match="0xc10b4"):
        t.words("probe pno2:0xc1174+1: peak 1, last [3f800000]\n")


def test_exact_round_trips_float32_and_cases_expand_per_velocity():
    assert t.exact(0.1) == "0.100000001"
    rows = t.expand()
    assert sum(1 for r in rows if r[0] == "attack") == 36
    assert {r[3] for r in rows if r[0] == "attack"} == {127, 20}
