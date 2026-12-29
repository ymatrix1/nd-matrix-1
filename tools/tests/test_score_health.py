import json
import signal
import subprocess

import score_health as sh


def line(entry, rms=0.1, silent=False, panic=None):
    render = {"frames": 10, "nan": 0, "inf": 0, "peak": 0.5, "rms": rms, "clipped": 0}
    render["silent"] = silent
    if panic:
        render = {"panic": panic}
    return {
        "entry": entry,
        "rms_delta_db": None,
        "renders": {"default": render, "firmware": render},
    }


def row(*a, **k):
    return sh.ps.render_row(line(*a, **k))


def test_shards_and_chunks_cover_every_program_once():
    seen = []
    for k in (1, 2, 3):
        for cmd in sh.sweep_commands("x", "b", (k, 3), 100, 10):
            opt = {name: int(cmd[cmd.index(name) + 1]) for name in ("--skip", "--every", "--limit")}
            assert opt["--limit"] <= sh.CHUNK
            seen += list(range(opt["--skip"], 1000, opt["--every"]))[: opt["--limit"]]
    assert sorted(seen) == list(range(100))


def test_run_sweep_joins_the_processes(tmp_path, monkeypatch):
    monkeypatch.delattr(signal, "SIGKILL", raising=False)  # as on Windows
    out = json.dumps(line("e")) + "\n"
    monkeypatch.setattr(
        sh.subprocess, "run", lambda cmd, **_: subprocess.CompletedProcess(cmd, 0, out)
    )
    rows = sh.run_sweep(tmp_path / "sweep", "b", (1, 1), 2, 100, sh.CHUNK + 1)
    assert [r["entry"] for r in rows] == ["e", "e"]


def test_a_chunk_killed_for_memory_runs_again_alone(tmp_path, monkeypatch):
    codes = [-sh.SIGKILL, 0]
    out = json.dumps(line("e")) + "\n"
    monkeypatch.setattr(
        sh.subprocess, "run", lambda cmd, **_: subprocess.CompletedProcess(cmd, codes.pop(0), out)
    )
    assert len(sh.run_sweep(tmp_path / "sweep", "b", (1, 1), 2, 100, 1)) == 1
    assert codes == []


def test_report_lists_moves_new_silence_and_failures():
    before = [row("a"), row("b"), row("c")]
    now = [row("a", 0.2), row("b", silent=True), row("c", panic="boom"), row("d")]
    out = sh.sweep_report(now, before)
    assert out["moved"] == [["a", 6.02]] and out["newly_silent"] == ["b"]
    assert out["problems"]["panic"] == 2 and out["failing"] and out["compared"] == 3
    assert "moved" not in sh.sweep_report(now)


def test_clips_read_both_formats_and_alarm_only_on_worse(tmp_path):
    states = tmp_path / "states.json"
    scores = {"x": {"score": 1.0}, "y": {"score": 2.0}}
    states.write_text(json.dumps({"states": {"b": scores}}))
    result = tmp_path / "result.json"
    clips = [
        {"id": "x", "variants": [{"variant": "v", "score": 1.6}, {"variant": "w", "score": 0}]}
    ]
    result.write_text(json.dumps({"clips": clips}))
    now = sh.clip_scores(result, "v", "b")
    before = sh.clip_scores(states, "v", "b")
    assert sh.clip_alarm(now, before) == {
        "compared": 1,
        "worse": [["x", 1.0, 1.6]],
        "missing": ["y"],
    }
    assert sh.clip_alarm(before, before)["worse"] == []
