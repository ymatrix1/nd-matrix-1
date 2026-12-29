import json
import os
import signal
import subprocess

import lle_full_census as fc
import score_factory as sf


def fake_bin(path, body):
    path.write_text(f"#!/bin/sh\n{body}\n")
    path.chmod(0o755)
    return path


def test_entries_are_read_from_the_backup_listing(tmp_path, monkeypatch):
    listing = "P/B b.ns4p (10 B, method=0)\nP/A.ns4p (1 B)\n"
    monkeypatch.setattr(
        sf.subprocess, "run", lambda cmd, **_: subprocess.CompletedProcess(cmd, 0, listing)
    )
    assert sf.entries_of(tmp_path / "ns4", tmp_path) == ["P/A.ns4p", "P/B b.ns4p"]


def test_the_core_renders_again_only_when_something_changed(tmp_path, monkeypatch):
    exe = fake_bin(tmp_path / "native", "true")
    backup = tmp_path / "bk"
    backup.write_bytes(b"bk")
    calls = []

    def run(cmd, **_):
        calls.append(cmd)
        (tmp_path / "work" / "index.jsonl").write_text("")
        return subprocess.CompletedProcess(cmd, 0)

    monkeypatch.setattr(sf.subprocess, "run", run)
    args = (exe, backup, tmp_path / "work", ["a"], 2)
    assert sf.render_core(*args, [])
    assert not sf.render_core(*args, [])
    stale = tmp_path / "work" / "progs" / "a.ns4p"
    stale.parent.mkdir()
    stale.write_bytes(b"old")
    assert sf.render_core(*args, ["--flag"])
    assert calls[-1][-1] == "--flag"
    assert not stale.exists()
    exe.write_text("#!/bin/sh\nexit 0\n# rebuilt\n")
    os.utime(exe, ns=(1, 1))
    assert sf.render_core(*args, ["--flag"])


def test_a_core_render_killed_for_memory_runs_again_alone(tmp_path, monkeypatch):
    exe = fake_bin(tmp_path / "native", "true")
    jobs = []

    def run(cmd, **_):
        n = int(cmd[cmd.index("--jobs") + 1])
        jobs.append(n)
        (tmp_path / "work" / "index.jsonl").write_text("")
        return subprocess.CompletedProcess(cmd, -sf.SIGKILL if n > 1 else 0)

    monkeypatch.setattr(sf.subprocess, "run", run)
    assert sf.render_core(exe, exe, tmp_path / "work", ["a"], 3, [])
    assert jobs == [3, 1]


def test_the_oracle_runs_only_for_cache_misses(tmp_path, monkeypatch):
    prog = tmp_path / "p"
    prog.write_bytes(b"p")
    dry = tmp_path / "d"
    dry.write_bytes(b"d")
    row = {"slug": "a", "engines": ["organ"], "program": str(prog), "dry_program": str(dry)}
    row["fx"] = "rvb"
    runs = []

    def oracle(work, _lle, _exe, row, variant):
        runs.append(variant)
        wav, status = fc.paths(work, row["slug"], variant)
        wav.parent.mkdir(parents=True, exist_ok=True)
        wav.write_bytes(variant.encode())
        status.write_text(json.dumps({"rc": 0}))
        return {"rc": 0}

    monkeypatch.setattr(fc, "run_oracle", oracle)
    cache = tmp_path / "cache"
    first = sf.render_oracle(tmp_path / "w1", tmp_path, tmp_path, [row], cache, 2, "s")
    again = sf.render_oracle(tmp_path / "w2", tmp_path, tmp_path, [row], cache, 2, "s")
    assert first == {"cached": 0, "rendered": 2, "failed": 0}
    assert again == {"cached": 2, "rendered": 0, "failed": 0}
    assert sorted(runs) == ["dry", "wet"]
    assert fc.paths(tmp_path / "w2", "a", "dry")[0].read_bytes() == b"dry"
    assert sf.variants(row | {"fx": "", "master_compressor": 0}) == ["wet"]


def test_a_failed_core_render_keeps_a_row(tmp_path, monkeypatch):
    for name in ("lle_census_native", "lle_engine_run"):
        fake_bin(tmp_path / name, "true")
    monkeypatch.setattr(sf, "entries_of", lambda *_: ["P/A.ns4p", "P/B.ns4p", "P/C.ns4p"])
    monkeypatch.setattr(sf, "render_core", lambda *_: True)
    monkeypatch.setattr(fc, "load_index", lambda _: [{"entry": "P/B.ns4p", "error": "boom"}])
    rows, info = sf.run(
        bin_dir=tmp_path,
        backup=tmp_path,
        lle_dir=tmp_path,
        work=tmp_path / "w",
        cache=tmp_path / "c",
        shard=(2, 2),
        jobs=1,
        core_jobs=1,
        flags=[],
    )
    assert info["programs"] == 1
    assert (rows[0]["slug"], rows[0]["status"]) == ("B", "native_failed")


def test_a_core_render_works_where_signal_has_no_sigkill(tmp_path, monkeypatch):
    monkeypatch.delattr(signal, "SIGKILL", raising=False)

    def run(cmd, **_):
        (tmp_path / "work" / "index.jsonl").write_text("")
        return subprocess.CompletedProcess(cmd, 0)

    monkeypatch.setattr(sf.subprocess, "run", run)
    exe = fake_bin(tmp_path / "native", "true")
    assert sf.render_core(exe, exe, tmp_path / "work", ["a"], 1, [])
