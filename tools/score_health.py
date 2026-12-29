#!/usr/bin/env python3
"""The two tiers of `score.py` that do not enter the score.

* `sweep`: the 384 program sweep (`program_sweep`, split over processes): panics, non-finite
  samples, silence, clipping and level moves against a baseline sweep.
* `clips`: the 17 clips, read from a `synth_validate.py` result, only as an alarm.
"""

from __future__ import annotations

import json
import math
import signal
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import program_sweep as ps

#: ASSUMED: a default render whose RMS moves this much against the baseline is listed.
MOVE_DB = 0.5
#: Programs one sweep process renders before it exits and frees their sounds.
CHUNK = 8
#: ASSUMED: a clip whose score grows by more than this against the baseline raises the alarm.
CLIP_ALARM_DB = 0.5


#: Windows has no `signal.SIGKILL`; 9 is its POSIX number.
SIGKILL = getattr(signal, "SIGKILL", 9)


def sweep_commands(
    exe: Path, backup: Path, shard: tuple[int, int], programs: int, frames: int
) -> list[list[str]]:
    """Short `program_sweep` processes of `CHUNK` programs, so no process keeps many sounds.
    Together they cover programs K-1, K-1+N, ... of the first `programs`."""
    k, n = shard
    mine = range(k - 1, programs, n)
    base = [str(exe), str(backup), "--frames", str(frames), "--every", str(n)]
    return [
        [*base, "--skip", str(mine[i]), "--limit", str(len(mine[i : i + CHUNK]))]
        for i in range(0, len(mine), CHUNK)
    ]


def run_sweep(
    exe: Path, backup: Path, shard: tuple[int, int], jobs: int, frames: int, programs: int
) -> list[dict]:
    """Health rows of this shard, sorted by entry."""

    def one(cmd: list[str]) -> subprocess.CompletedProcess:
        return subprocess.run(cmd, capture_output=True, text=True, check=False)

    commands = sweep_commands(exe, backup, shard, programs, frames)
    with ThreadPoolExecutor(jobs) as pool:
        done = list(pool.map(one, commands))
    for i, proc in enumerate(done):
        if proc.returncode == -SIGKILL and jobs > 1:  # out of memory: alone this time
            print(f"sweep chunk {i} was killed, running it alone", file=sys.stderr, flush=True)
            done[i] = one(commands[i])
        done[i].check_returncode()
    lines = [x for proc in done for x in proc.stdout.splitlines() if x]
    return sorted((ps.render_row(json.loads(x)) for x in lines), key=lambda r: r["entry"])


def sweep_report(rows: list[dict], baseline: list[dict] | None = None) -> dict:
    """Problem counts, and the default renders that moved against `baseline` rows."""
    found = ps.outliers(rows)
    out = {"programs": len(rows), "problems": {k: len(v) for k, v in found.items()}}
    out["failing"] = found["panic"] + found["non_finite"]
    if baseline is None:
        return out
    before = {r["entry"]: r["default"] for r in baseline}
    moved, newly_silent = [], []
    for r in rows:
        a, b = before.get(r["entry"]), r["default"]
        if not a or "panic" in a or "panic" in b:
            continue
        if b["silent"] and not a["silent"]:
            newly_silent.append(r["entry"])
        elif a["rms"] > 0 and b["rms"] > 0:
            db = 20.0 * math.log10(b["rms"] / a["rms"])
            if abs(db) > MOVE_DB:
                moved.append([r["entry"], round(db, 2)])
    out["compared"] = sum(r["entry"] in before for r in rows)
    out["moved"] = sorted(moved, key=lambda m: -abs(m[1]))
    out["newly_silent"] = newly_silent
    return out


def clip_scores(path: Path, variant: str, state: str) -> dict[str, float]:
    """Clip to score from a `synth_validate.py` result (`variant`) or from a states file such as
    `docs/research/data/guard_17_states.json` (`state`)."""
    data = json.loads(path.read_text(encoding="utf-8"))
    if "states" in data:
        return {clip: row["score"] for clip, row in data["states"][state].items()}
    return {
        c["id"]: r["score"] for c in data["clips"] for r in c["variants"] if r["variant"] == variant
    }


def clip_alarm(now: dict[str, float], before: dict[str, float]) -> dict:
    """Clips that got worse than `CLIP_ALARM_DB`, and those the result does not cover."""
    worse = [
        [c, before[c], now[c]]
        for c in sorted(now)
        if c in before and now[c] - before[c] > CLIP_ALARM_DB
    ]
    return {
        "compared": len(set(now) & set(before)),
        "worse": worse,
        "missing": sorted(set(before) - set(now)),
    }
