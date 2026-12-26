import lle_census_audio as au
import numpy as np
import pytest
import score_metrics as sm


def tone(rate, seconds=1.0, hz=440.0, gain=0.5, side=0.0):
    t = np.arange(int(rate * seconds)) / rate
    x = gain * np.sin(2 * np.pi * hz * t)
    s = side * np.sin(2 * np.pi * 3 * hz * t)
    return np.stack([x + s, x - s], axis=1)


def test_the_census_windows_give_the_census_numbers():
    frames = au.frame_of_tick(14000)
    x = tone(au.RATE, frames / au.RATE + 0.01, side=0.05)
    got, want = sm.measure(x, au.RATE, au.HELD, au.TAIL), au.measure(x)
    for k in ("level", "tail", "width"):
        assert got[k] == pytest.approx(want[k])
    np.testing.assert_allclose(got["bands"], want["bands"])


def test_gaps_are_candidate_minus_reference_and_unreadable_ones_are_none():
    ref = sm.measure(tone(48000), 48000, (0, 24000), (24000, 48000))
    loud = sm.measure(tone(48000, gain=1.0), 48000, (0, 24000), None)
    g = sm.gaps(loud, ref, mono_reference=True)
    assert g["level"] == pytest.approx(6.02, abs=0.05)
    assert g["colour"] == pytest.approx(0.0, abs=0.01)
    assert g["tail"] is None and g["width"] is None


def test_an_empty_held_window_is_an_error():
    with pytest.raises(ValueError):
        sm.measure(tone(48000), 48000, (10, 10), None)


def test_score_takes_the_worst_metric_and_skips_missing_ones():
    score, worst, excess = sm.score_of({"level": 6.0, "colour": 2.0, "tail": None, "width": 20.0})
    assert (score, worst, excess) == (2.0, "level", pytest.approx(2.0))
    assert sm.score_of({})[0] == 0.0


def hw(ident, level, side="core"):
    gaps = {"level": level, "colour": 4.0, "tail": None, "width": 0.0}
    return {"id": ident, "side": side, "status": "ok", "gaps": gaps}


def test_hardware_level_is_relative_to_the_whole_set():
    rows = sm.rank_hw([hw("a", 10.0), hw("b", 10.0), hw("c", 19.0)])
    assert rows[0]["id"] == "c" and rows[0]["level_rel"] == 9.0 and rows[0]["score"] == 3.0
    assert [r["score"] for r in rows[1:]] == [1.0, 1.0]
    failed = sm.rank_hw([{"id": "x", "side": "core", "status": "failed"}])
    assert "score" not in failed[0]
    assert sm.totals(rows) == {
        "rows": 3,
        "scored": 3,
        "median_score": 1.0,
        "over_limit": 1,
        "excess": 2.0,
    }


def test_factory_rank_keeps_the_census_score_and_adds_excess():
    row = dict.fromkeys(sm.cm.FIELDS, "")
    row.update(slug="a", engines="organ", config="fw", status="ok")
    for k in ("level", "colour", "tail", "width"):
        row.update({f"wet_{k}": "0.0", f"dry_{k}": "0.0", f"fx_{k}": "0.0"})
    row["wet_colour"] = row["dry_colour"] = "8.0"
    out = sm.rank_factory([row])
    assert out[0]["score"] == "2.00" and out[0]["excess"] == 1.0
    assert row["score"] == "", "the raw row is not changed"
