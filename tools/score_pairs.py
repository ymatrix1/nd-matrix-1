#!/usr/bin/env python3
"""Hardware tier of `score.py`: local program plus recording pairs against the core (and against
a pre-rendered LLE WAV when the pair has one).

A pairs directory is read recursively for `*.pair.json`, paths relative to the file:

    {"program": "p.ns4p", "audio": "hw.mp3", "events": "notes.json",
     "start_s": 0.5, "window_s": [0.0, 4.0], "flags": ["--cc", "1:127@0"],
     "backup": "other.ns4b", "lle": "lle.wav"}

Only `program`, `audio` and `events` are required (`events` is the `ns4 render-patch --events`
JSON). `start_s` is the time of the events' zero in the recording; without it the first onsets are
aligned. `window_s` (events time) replaces the held window and drops the tail. Rows carry a hash
of the pair's content as `id`, never its name: the recordings are third party.
"""

from __future__ import annotations

import hashlib
import json
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import lle_census_audio as au
import numpy as np
import score_cache
import score_metrics as sm

RATE = 48_000
#: The census windows: 30 ms after the first onset, 20 ms after the last release.
HELD_SKIP_S, TAIL_SKIP_S = 0.030, 0.020
#: ASSUMED: tail length scored after the last release of a recording.
TAIL_S = 1.5
#: ASSUMED: the onset is the first sample within this range of the peak.
ONSET_RANGE_DB = 40.0
#: ASSUMED: a recording with side over mid under this carries no stereo information.
MONO_DB = -60.0


def discover(root: Path) -> list[dict]:
    """Pairs under `root`, with absolute paths and an anonymous content id, sorted by id."""
    pairs = []
    for spec in sorted(root.rglob("*.pair.json")):
        pair = json.loads(spec.read_text(encoding="utf-8"))
        for name in ("program", "audio", "events"):
            if name not in pair:
                raise ValueError(f"{spec.name}: no '{name}'")
        for name in ("program", "audio", "events", "backup", "lle"):
            if pair.get(name):
                pair[name] = str((spec.parent / pair[name]).resolve())
                if not Path(pair[name]).is_file():
                    raise ValueError(f"{spec.name}: missing file for '{name}'")
        content = "".join(score_cache.file_hash(Path(pair[k])) for k in ("program", "audio"))
        content += score_cache.file_hash(Path(pair["events"]))
        pair["id"] = "hw-" + hashlib.sha256(content.encode()).hexdigest()[:10]
        pair["name"] = spec.name.removesuffix(".pair.json")
        pairs.append(pair)
    return sorted(pairs, key=lambda p: p["id"])


def decode(path: Path) -> np.ndarray:
    """Any audio file as stereo frames at `RATE` (ffmpeg)."""
    cmd = ["ffmpeg", "-v", "error", "-nostdin", "-i", str(path)]
    cmd += ["-f", "f32le", "-ac", "2", "-ar", str(RATE), "-"]
    raw = subprocess.run(cmd, capture_output=True, check=True).stdout
    return np.frombuffer(raw, dtype="<f4").reshape(-1, 2).astype(np.float64)


def onset(x: np.ndarray) -> int:
    env = np.abs(x).max(axis=1)
    if len(env) == 0 or env.max() <= 0:
        return 0
    return int(np.argmax(env >= env.max() * 10 ** (-ONSET_RANGE_DB / 20.0)))


def note_span(events_json: str) -> tuple[float, float]:
    """First onset and last release (s) of a `--events` file."""
    data = json.loads(events_json)
    events = data.get("events", data) if isinstance(data, dict) else data
    return (min(e["onset_s"] for e in events), max(e["offset_s"] for e in events))


def windows(pair: dict, span: tuple[float, float], frames: int) -> tuple:
    """Held and tail frame ranges on the events time axis, clipped to `frames`."""

    def at(seconds: float) -> int:
        return min(max(round(seconds * RATE), 0), frames)

    if pair.get("window_s"):
        return (at(pair["window_s"][0]), at(pair["window_s"][1])), None
    held = (at(span[0] + HELD_SKIP_S), at(span[1]))
    tail = (at(span[1] + TAIL_SKIP_S), at(span[1] + TAIL_SKIP_S + TAIL_S))
    return held, tail if tail[1] - tail[0] >= at(0.1) else None


def align(hw: np.ndarray, core: np.ndarray, start_s: float | None) -> np.ndarray:
    """The recording shifted onto the core's time axis."""
    shift = round(start_s * RATE) if start_s is not None else onset(hw) - onset(core)
    if shift >= 0:
        return hw[shift:]
    return np.concatenate([np.zeros((-shift, 2)), hw])


def render_command(ns4: Path, pair: dict, backup: Path | None, wav: Path, seconds: float) -> list:
    backup = pair.get("backup") or backup
    cmd = [str(ns4), "render-patch", pair["program"]]
    if backup:
        cmd += ["--backup", str(backup), "--program-file", pair["program"]]
    cmd += ["--events", pair["events"], "--frames", str(round(seconds * RATE)), "--wav", str(wav)]
    return cmd + list(pair.get("flags", []))


def score_pair(ns4: Path, pair: dict, backup: Path | None, work: Path) -> list[dict]:
    """Raw gap rows of one pair: `core` against the recording and, with `lle`, the LLE too."""
    base = {"tier": "hw", "id": pair["id"]}
    try:
        span = note_span(Path(pair["events"]).read_text(encoding="utf-8"))
        seconds = max(span[1], (pair.get("window_s") or [0, 0])[1]) + TAIL_SKIP_S + TAIL_S
        wav = work / "hw" / f"{pair['id']}.wav"
        wav.parent.mkdir(parents=True, exist_ok=True)
        cmd = render_command(ns4, pair, backup, wav, seconds)
        subprocess.run(cmd, capture_output=True, check=True)
        core = au.read_wav(wav)
        hw = align(decode(Path(pair["audio"])), core, pair.get("start_s"))
        mid, side = hw[:, 0] + hw[:, 1], hw[:, 0] - hw[:, 1]
        mono = au.db(float(np.sum(side**2)) / max(float(np.sum(mid**2)), 1e-30)) < MONO_DB
        sides = {"core": core}
        if pair.get("lle"):
            lle = decode(Path(pair["lle"]))
            sides["lle"] = align(lle, core, None)
        rows = []
        for side_name, x in sides.items():
            frames = min(len(x), len(hw))
            held, tail = windows(pair, span, frames)
            ref, cand = (sm.measure(y, RATE, held, tail) for y in (hw, x))
            row = base | {"side": side_name, "status": "ok"}
            if au.silent(ref) or au.silent(cand):
                row["status"] = "silent"
            else:
                row["gaps"] = sm.gaps(cand, ref, mono)
            rows.append(row)
        return rows
    except subprocess.CalledProcessError as e:
        error = (e.stderr or b"").decode(errors="replace")[-300:]
    except (OSError, ValueError, KeyError) as e:
        error = str(e)[-300:]
    return [base | {"side": "core", "status": "failed", "error": error}]


def run(pairs: list[dict], ns4: Path, backup: Path | None, work: Path, jobs: int) -> list[dict]:
    with ThreadPoolExecutor(jobs) as pool:
        done = pool.map(lambda p: score_pair(ns4, p, backup, work), pairs)
        return [row for rows in done for row in rows]
