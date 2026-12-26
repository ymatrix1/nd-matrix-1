import pytest
import score_report as sr


def shard(k, n, stamp="s", hw=None):
    out = {"schema": 1, "shard": [k, n], "info": {"factory": {"core_stamp": stamp}}}
    out["info"]["factory"]["oracle_stamp"] = "o"
    if hw:
        out["hw"] = hw
    return out


def hw(ident, level):
    gaps = {"level": level, "colour": 2.0, "tail": 1.0, "width": None}
    return {"tier": "hw", "id": ident, "side": "core", "status": "ok", "gaps": gaps}


def test_merge_refuses_shards_of_different_factory_builds():
    a, b = shard(1, 2), shard(2, 2, "new build")
    a["factory"], b["factory"] = [], []
    with pytest.raises(ValueError, match="factory core_stamp"):
        sr.merge([a, b])


def test_merge_scores_over_the_whole_set():
    a, b = shard(1, 2, hw=[hw("a", 0.0)]), shard(2, 2, hw=[hw("b", 30.0), hw("c", 0.0)])
    merged = sr.merge([b, a])
    report = sr.scored(merged)
    worst = report["hw"]["rows"][0]
    assert worst["id"] == "b" and worst["score"] == 10.0
    alone = sr.scored(sr.merge([b], partial=True))["hw"]["rows"][0]
    assert alone["score"] == 5.0, "a shard alone has another median"
    text = sr.markdown(merged, report)
    assert "| b | core | 10.00 | level | 30.0 | 2.0 | 1.0 |  |" in text


@pytest.mark.parametrize(
    "shards, why",
    [
        ([], "no shard"),
        ([shard(1, 2)], "missing shards"),
        ([shard(1, 2), shard(1, 2)], "repeated"),
        ([shard(1, 2), shard(2, 3)], "splits"),
        ([shard(1, 2, hw=[hw("a", 0)]), shard(2, 2)], "different tiers"),
        ([{"schema": 9}], "schema"),
    ],
)
def test_merge_refuses(shards, why):
    with pytest.raises(ValueError, match=why):
        sr.merge(shards)


def test_the_report_has_sweep_and_clip_sections():
    result = {
        "schema": 1,
        "shard": [1, 1],
        "info": {},
        "missing": [2],
        "sweep": [],
        "clips": {"now": {"x": 3.0}, "before": {"x": 1.0, "y": 1.0}},
    }
    text = sr.markdown(result, sr.scored(result))
    assert "PARTIAL" in text and "Sweep: 0 programs" in text
    assert "ALARM" in text and "Not rendered: y." in text
