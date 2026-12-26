import argparse
import json

import pytest
import score


def test_shard_is_k_of_n():
    assert score.parse_shard("2/4") == (2, 4)
    for bad in ("0/4", "5/4", "1", "a/2"):
        with pytest.raises(argparse.ArgumentTypeError):
            score.parse_shard(bad)


def test_run_needs_a_tier_and_a_backup(tmp_path):
    with pytest.raises(SystemExit, match="nothing to do"):
        score.main(["run", "--out", str(tmp_path)])
    with pytest.raises(SystemExit, match="--backup"):
        score.main(["run", "--out", str(tmp_path), "--sweep"])


def test_clip_shards_run_and_merge(tmp_path, capsys):
    result = tmp_path / "r.json"
    clips = [{"id": "lead_smooth", "variants": [{"variant": "strip+st+tbl", "score": 9.0}]}]
    result.write_text(json.dumps({"clips": clips}))
    out = tmp_path / "out"
    for k in (1, 2):
        args = ["run", "--out", str(out), "--clips", str(result), "--shard", f"{k}/2"]
        assert score.main(args) == 0
    shards = [str(out / f"shard-{k}-of-2.json") for k in (1, 2)]
    assert score.main(["merge", *shards, "--out", str(out)]) == 0
    assert "ALARM" in (out / "report.md").read_text()
    assert json.loads((out / "report-scored.json").read_text())["clips"]["compared"] == 1
    with pytest.raises(SystemExit, match="missing"):
        score.main(["merge", shards[0], "--out", str(out)])
    assert "ALARM" in capsys.readouterr().out
