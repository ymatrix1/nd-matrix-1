#!/usr/bin/env python3
"""Measures behind ``docs/research/library-demos-harpsichord-pedal.md``. Prints numbers only.

``hashes URLS DIR``: ``url,bytes,sha256`` of each downloaded file, for the data CSV.
``keyoff FILE T...``: level 150 ms after a release at ``T`` against the 0.3 s before it.
``colour FILE EVENTS``: octave bands in the windows after onsets that are clear of releases.
``levels FILE START STEP COUNT``: held decay, relative to the first window.
``scan FILE...``: quiet-floor transients (a pedal event without a note would be one).
``press PEDAL CHORD``: peak of a pedal press and release against a played chord.
Audio is read through ffmpeg.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path
from typing import Sequence
from urllib.parse import unquote

import numpy as np
from demo_tail import RATE, level_db, load

OCTAVES = tuple(63 * 2**k for k in range(9))
#: EMPIRICAL: the key-off window starts this long after the release and lasts one window.
KEYOFF_AFTER_S = 0.15
KEYOFF_WINDOW_S = 0.05
#: EMPIRICAL: an onset counts when no release falls this close before (s) or after it.
RELEASE_BEFORE_S = 0.25
RELEASE_AFTER_S = 0.14
ONSET_WINDOW_S = 0.12


def manifest(urls: Sequence[str], folder: Path) -> list[str]:
    """CSV rows of the files of ``folder`` named after ``urls`` (spaces as ``_``)."""
    rows = []
    for url in urls:
        name = unquote(url.rsplit("/", 1)[-1]).replace(" ", "_")
        path = folder / name
        if not path.is_file():
            path = folder / url.rsplit("/", 1)[-1].replace("%20", "_")
        data = path.read_bytes()
        rows.append(f"{url},{len(data)},{hashlib.sha256(data).hexdigest()}")
    return rows


def between(x: np.ndarray, start_s: float, end_s: float, rate: int = RATE) -> np.ndarray:
    return x[max(int(start_s * rate), 0) : int(end_s * rate)]


def keyoff(x: np.ndarray, release_s: float, rate: int = RATE) -> float:
    """Level (dB) just after a release, relative to the 0.3 s before it."""
    before = level_db(between(x, release_s - 0.3, release_s - 0.02, rate))
    start = release_s + KEYOFF_AFTER_S
    return level_db(between(x, start, start + KEYOFF_WINDOW_S, rate)) - before


def clear_onsets(events: list[dict], until_s: float) -> list[float]:
    """Onsets before ``until_s`` with no release close by."""
    offs = [e["offset_s"] for e in events]
    return [
        e["onset_s"]
        for e in events
        if e["onset_s"] < until_s
        and not any(-RELEASE_AFTER_S < e["onset_s"] - o < RELEASE_BEFORE_S for o in offs)
    ]


def colour(x: np.ndarray, onsets: Sequence[float], rate: int = RATE) -> list[float]:
    """Octave levels summed over the onset windows, against the 252 Hz to 2 kHz mean."""
    size = 1 << 14
    power = np.zeros(size // 2 + 1)
    for t in onsets:
        s = between(x, t, t + ONSET_WINDOW_S, rate).mean(axis=1)
        power += np.abs(np.fft.rfft(s * np.hanning(len(s)), size)) ** 2
    f = np.fft.rfftfreq(size, 1 / rate)
    bands = np.array(
        [10 * np.log10(power[(f >= c / 2**0.5) & (f < c * 2**0.5)].sum() + 1e-20) for c in OCTAVES]
    )
    return [float(v) for v in bands - bands[2:6].mean()]


def levels(
    x: np.ndarray, start_s: float, step_s: float, count: int, rate: int = RATE
) -> list[float]:
    values = [
        level_db(between(x, start_s + k * step_s, start_s + (k + 1) * step_s, rate))
        for k in range(count)
    ]
    return [v - values[0] for v in values]


def scan(x: np.ndarray, rate: int = RATE) -> list[dict]:
    """Transients that rise 10 dB over the floor and stay 20 dB under the loud level.

    ``where`` is ``pre`` (before the first loud window), ``post`` (after the last) or ``mid``.
    ``tone`` is the share of 60 to 4000 Hz power in the 40 strongest bins: near 1 is a note.
    """
    hop = rate // 100
    n = len(x) // hop
    env = np.array([level_db(x[i * hop : (i + 1) * hop]) for i in range(n)])
    peak = float(np.percentile(env, 99))
    loud = np.nonzero(env > peak - 25)[0]
    first, last = int(loud[0]), int(loud[-1])
    found, i = [], 4
    while i < n - 2:
        floor = float(np.median(env[max(i - 30, 0) : i]) if i >= 10 else env[:i].min())
        rise = env[i] - floor >= 10 and env[i] - env[i - 4] >= 8
        if not (rise and env[i] < peak - 20 and env[i] > max(peak - 60, -90)):
            i += 1
            continue
        j = i
        while j < n - 1 and env[j] > floor + 4 and j < i + 60:
            j += 1
        mono = x[i * hop : (j + 1) * hop].mean(axis=1)
        if len(mono) >= 256 and env[i : j + 1].max() < peak - 20:
            size = max(1 << 14, len(mono))
            power = np.abs(np.fft.rfft(mono * np.hanning(len(mono)), size)) ** 2
            f = np.fft.rfftfreq(size, 1 / rate)
            band = power[(f > 60) & (f < 4000)]
            found.append(
                {
                    "where": "pre" if i < first else "post" if i > last else "mid",
                    "time_s": i / 100,
                    "under_db": float(env[i : j + 1].max() - peak),
                    "centroid_hz": float((f * power)[f > 15].sum() / power[f > 15].sum()),
                    "tone": float(np.sort(band)[-40:].sum() / band.sum()),
                }
            )
        i = j + 20
    return found


def peak_db(x: np.ndarray) -> float:
    return float(20 * np.log10(np.abs(x).max() + 1e-12))


def press(pedal: np.ndarray, chord: np.ndarray, rate: int = RATE) -> tuple[float, float]:
    """Press and release peaks of ``pedal`` (at 0.5 s and 2.5 s) against the chord's peak."""
    ref = peak_db(between(chord, 0.4, 1.5, rate))
    return (
        peak_db(between(pedal, 0.45, 1.6, rate)) - ref,
        peak_db(between(pedal, 2.45, 3.8, rate)) - ref,
    )


def main(argv: Sequence[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name, args in (
        ("hashes", ("urls", "folder")),
        ("keyoff", ("file",)),
        ("colour", ("file", "events")),
        ("levels", ("file",)),
        ("press", ("pedal", "chord")),
    ):
        p = sub.add_parser(name)
        for a in args:
            p.add_argument(a)
        if name == "keyoff":
            p.add_argument("times", type=float, nargs="+")
        if name == "levels":
            p.add_argument("start", type=float)
            p.add_argument("step", type=float)
            p.add_argument("count", type=int)
    sub.add_parser("scan").add_argument("files", nargs="+")
    ns = ap.parse_args(argv)
    if ns.cmd == "hashes":
        print("\n".join(manifest(Path(ns.urls).read_text().split(), Path(ns.folder))))
    elif ns.cmd == "keyoff":
        x = load(ns.file)
        print(" ".join(f"{keyoff(x, t):+.0f}" for t in ns.times))
    elif ns.cmd == "colour":
        events = json.loads(Path(ns.events).read_text())["events"]
        onsets = clear_onsets(events, 29.5)
        print(len(onsets), " ".join(f"{v:+.0f}" for v in colour(load(ns.file), onsets)))
    elif ns.cmd == "levels":
        print(" ".join(f"{v:+.0f}" for v in levels(load(ns.file), ns.start, ns.step, ns.count)))
    elif ns.cmd == "press":
        down, up = press(load(ns.pedal), load(ns.chord))
        print(f"press={down:+.1f} release={up:+.1f}")
    else:
        for path in ns.files:
            for e in scan(load(path)):
                print(
                    f"{Path(path).name} {e['where']} {e['time_s']:.2f} under={e['under_db']:.0f}"
                    f" centroid={e['centroid_hz']:.0f} tone={e['tone']:.2f}"
                )
    return 0


if __name__ == "__main__":
    sys.exit(main())
