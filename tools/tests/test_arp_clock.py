import json
import os
import sys

import pytest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

import arp_clock as a  # noqa: E402

DATA = os.path.join(os.path.dirname(__file__), "..", "..", "docs", "research", "data")
ONSETS = os.path.join(DATA, "arp-video-onsets.json")


def test_the_tempo_word_is_the_one_the_arm_sends():
    """Five words captured from the ARM, docs/research/data/pump-clock-arm-words.csv."""
    with open(os.path.join(DATA, "pump-clock-arm-words.csv"), encoding="utf-8") as f:
        rows = [line.split(",") for line in f.read().splitlines()[1:]]
    assert len(rows) == 5
    for bpm, word, *_ in rows:
        assert a.tempo_word(float(bpm)) == int(word, 16), bpm


def test_the_step_uses_the_floored_per_pass_step():
    # 15 / tempo seconds, plus what the floor of `tempo_word >> 8` costs (below 0.01 %)
    for bpm in (100, 120):
        ideal = 15000.0 / bpm
        assert ideal <= a.arp_step_ms(bpm) < ideal * 1.0001
    assert a.arp_step_ms(100) == pytest.approx(150.0004, abs=0.0001)


def test_each_window_gives_one_estimate_from_its_longest_lag():
    report = {"windows": [{"from_s": 0, "peaks": [[149.0, 0.9], [751.0, 0.5]]}]}
    assert a.measured_steps_ms(report, 150.0) == [pytest.approx(150.2)]
    with pytest.raises(ValueError, match="no lag"):
        a.measured_steps_ms({"windows": [{"from_s": 1, "peaks": [[10.0, 0.9]]}]}, 150.0)


def test_the_committed_video_numbers_bound_the_audio_clock(capsys):
    with open(ONSETS, encoding="utf-8") as f:
        c = a.arp_check(json.load(f), 100)
    assert c.ppm == pytest.approx(202, abs=2)
    assert c.spread_ppm == pytest.approx(200, abs=2)
    # a 48 kHz clock would be 106,000 ppm off, a 44.1 kHz one 16,000 ppm
    assert abs(c.ppm) + c.spread_ppm < 500
    assert a.main([ONSETS, "--tempo", "100"]) == 0
    assert "+202 ppm" in capsys.readouterr().out
