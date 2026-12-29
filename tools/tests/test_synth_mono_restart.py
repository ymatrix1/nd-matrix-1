import struct

import pytest
import synth_mono_restart as mr


def test_every_case_runs_in_both_modes():
    assert len(mr.jobs()) == 2 * sum(len(c[3]) for c in mr.CASES.values())


def test_the_command_plays_the_case_and_probes_three_words(tmp_path):
    cmd = mr.command(tmp_path / "run", tmp_path, "return", 5620)
    assert cmd.count("--note-on") == 2 and cmd.count("--note-off") == 1
    assert cmd.count("--probe") == 3 and "5620" in cmd


def test_levels_reads_the_probe_words(monkeypatch):
    half = struct.unpack("<I", struct.pack("<f", 0.5))[0]
    monkeypatch.setattr(mr.vs, "parse_probes", lambda _: {a: [half] for a in mr.WORDS.values()})
    assert mr.levels("") == dict.fromkeys(mr.WORDS, "0.500000")


def test_levels_refuses_a_missing_word(monkeypatch):
    monkeypatch.setattr(mr.vs, "parse_probes", lambda _: {})
    with pytest.raises(RuntimeError):
        mr.levels("")
