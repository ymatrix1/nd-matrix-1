#!/usr/bin/env python3
"""Which keys were held under an arpeggio in a recording, found by rendering candidates.

The program is known, so the arpeggiator, its rate, the tempo, the split zone and the range are
all given. Each candidate key set is rendered with the native engine (`ns4 render-patch`) and
compared with the recording by pitch only: one pitch per arpeggio step, the share of steps with
the same MIDI note at the best cyclic step offset. Timbre and level do not enter the score.

    python tools/arp_note_search.py program.ns4p recording.wav --from-s 0 --to-s 4 \\
        --step-s 0.1171875 --lo 89 --hi 108 --max-keys 3 --ns4 target/release/ns4

EMPIRICAL: the pitch of a step is a harmonic sum heuristic; the same estimator reads the recording
and every render, so an octave reading that depends on the waveform (a sub oscillator) cancels as
far as the render's waveform matches. Proof of concept for monophonic arpeggios with the layer
heard alone; the step length must be known. The recording and the found notes stay out of git
(`docs/research/forum-recordings-hardware-vs-models.md`).
"""

from __future__ import annotations

import argparse
import itertools
import json
import subprocess
import sys
import tempfile
from collections.abc import Callable, Iterable, Sequence
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from arp_video_onsets import NFFT as FLUX_NFFT
from arp_video_onsets import onset_flux
from hw_compare_core import read_wav
from sample_pitch_census import image_dir

# ASSUMED: pitch range searched, wide enough for the arpeggios tried; a note outside it is misread.
PITCH_LO, PITCH_HI = 48, 112
# ASSUMED: FFT length (0.73 Hz bins at 48 kHz) and harmonics summed; textbook pitch-reader values.
NFFT = 1 << 16
HARMONICS = 6
# ASSUMED: each next harmonic weighs this much of the one before.
HARMONIC_DECAY = 0.8
# ASSUMED: half width of a partial's peak search, in semitones.
PEAK_SEMITONES = 0.35
# ASSUMED: a fundamental below this share of the strongest bin above `FLOOR_HZ` is no note.
FUNDAMENTAL_SHARE, FLOOR_HZ = 0.05, 100
# ASSUMED: a segment whose peak stays below this is silent.
SILENCE = 1e-5
# ASSUMED: window inside one step, after the attack and before the next note (skip in s, share
# of the step). The synthesised arpeggios of the tests read right with it.
SKIP_S, WINDOW = 0.004, 0.8
# EMPIRICAL: the flux of `arp_video_onsets` rises when an onset enters its window, so a frame time
# leads the onset by about one window (samples; checked by `test_the_step_grid_is_found`).
FLUX_LEAD = FLUX_NFFT - 48
# ASSUMED: tick of the note-on after the boot, long enough for the program to be installed.
LLE_NOTE_TICK = 1500
# VERIFIED: ticks per second = the `--ticks` usage text of
# `crates/nord-tools/src/bin/lle_engine_run.rs`; a run of 92,700 ticks reported 3.862 s.
TICK_RATE = 24_000


def step_phase(x: np.ndarray, sr: int, step_s: float) -> float:
    """Onset time of the step grid (s, `0..step_s`): circular mean of the spectral flux."""
    flux, dt = onset_flux(x, sr)
    t = np.arange(len(flux)) * dt + FLUX_LEAD / sr
    z = np.sum(flux * np.exp(2j * np.pi * t / step_s))
    return float(np.angle(z) / (2 * np.pi) * step_s % step_s)


def step_pitch(segment: np.ndarray, sr: int) -> int | None:
    """MIDI note with the largest harmonic sum in `segment`, `None` when it is silent."""
    if len(segment) < 64 or float(np.max(np.abs(segment))) < SILENCE:
        return None
    mag = np.abs(np.fft.rfft(segment * np.hanning(len(segment)), NFFT))
    df = sr / NFFT
    top = float(mag[int(FLOOR_HZ / df) :].max())

    def peak(freq: float) -> float:
        half = 2 ** (PEAK_SEMITONES / 12)
        a, b = int(freq / half / df), int(freq * half / df) + 2
        return float(mag[a:b].max()) if b < len(mag) else 0.0

    best, note = 0.0, None
    for midi in range(PITCH_LO, PITCH_HI + 1):
        f0 = 440.0 * 2 ** ((midi - 69) / 12)
        fundamental = peak(f0)
        if fundamental < FUNDAMENTAL_SHARE * top:
            continue
        score = sum(
            np.sqrt(peak(f0 * h)) * HARMONIC_DECAY ** (h - 1) for h in range(1, HARMONICS + 1)
        )
        if score > best:
            best, note = score, midi
    return note


def step_pitches(x: np.ndarray, sr: int, step_s: float, count: int) -> list[int | None]:
    """One pitch per step, from the first step of the grid found in `x`."""
    t0 = step_phase(x, sr, step_s)
    # a grid that sits just before 0 wraps to the end of the first step
    if t0 > 0.8 * step_s:
        t0 -= step_s
    out = []
    for k in range(count):
        a = max(0, int((t0 + k * step_s + SKIP_S) * sr))
        b = a + int(WINDOW * step_s * sr)
        if b > len(x):
            break
        out.append(step_pitch(x[a:b], sr))
    return out


def match(rec: Sequence[int | None], cand: Sequence[int | None], fold: bool = False):
    """`(share of equal steps, offset)`: `cand[offset + k]` against `rec[k]`, best offset.

    Silent steps of the recording are not counted. With `fold` notes count modulo the octave.
    """
    used = [k for k, v in enumerate(rec) if v is not None]
    best = (0.0, 0)
    for off in range(max(1, len(cand) - len(rec) + 1)):
        same = 0
        for k in used:
            if off + k >= len(cand) or cand[off + k] is None:
                continue
            a, b = rec[k], cand[off + k]
            same += (a - b) % 12 == 0 if fold else a == b
        share = same / len(used) if used else 0.0
        if share > best[0]:
            best = (share, off)
    return best


def key_sets(lo: int, hi: int, max_keys: int, min_keys: int = 1) -> Iterable[tuple[int, ...]]:
    """Every set of `min_keys` to `max_keys` keys in `lo..=hi`."""
    for n in range(min_keys, max_keys + 1):
        yield from itertools.combinations(range(lo, hi + 1), n)


def events(keys: Sequence[int], seconds: float) -> dict:
    """`--events` JSON holding `keys` for `seconds`."""
    return {"events": [{"midi": k, "onset_s": 0.0, "offset_s": seconds} for k in keys]}


def run_render(cmd: list[str], timeout: float) -> None:
    """Runs a renderer; a failure carries the end of what the renderer printed."""
    done = subprocess.run(cmd, capture_output=True, text=True, errors="replace", timeout=timeout)
    if done.returncode:
        detail = (done.stderr or done.stdout).strip()[-2000:]
        raise RuntimeError(f"{cmd[0]} exited with {done.returncode}: {detail}")


def ns4_renderer(ns4: Path, program: Path, seconds: float):
    """`keys -> (rate, mono)` through `ns4 render-patch`."""

    def render(keys: tuple[int, ...]) -> tuple[int, np.ndarray]:
        with tempfile.TemporaryDirectory() as tmp:
            ev, wav = Path(tmp) / "ev.json", Path(tmp) / "out.wav"
            ev.write_text(json.dumps(events(keys, seconds)))
            cmd = [str(ns4), "render-patch", str(program), "--events", str(ev)]
            cmd += ["--frames", str(int(seconds * 48_000)), "--wav", str(wav)]
            run_render(cmd, timeout=600)
            rate, x = read_wav(wav)
        return rate, x.mean(axis=1)

    return render


def lle_command(binary: Path, image: Path, keys: Sequence[int], seconds: float, wav: Path):
    """`lle_engine_run` holding `keys` for `seconds`, firmware routing and Master Clock."""
    ticks = LLE_NOTE_TICK + int(seconds * TICK_RATE)
    cmd = [str(binary), "--dir", str(image), "--runs", "1", "--ticks", str(ticks)]
    cmd += ["--keep-boot-ports", "--volume", "127", "--fx-routing", "firmware"]
    cmd += ["--master-clock", "--wav", str(wav)]
    for k in keys:
        cmd += ["--note-on", f"{LLE_NOTE_TICK}:{k}:100"]
    return cmd


def lle_renderer(binary: Path, lle_dir: Path, program: Path, seconds: float):
    """`keys -> (rate, mono)` through the LLE, on a private copy of the image directory."""

    def render(keys: tuple[int, ...]) -> tuple[int, np.ndarray]:
        with tempfile.TemporaryDirectory() as tmp:
            image = image_dir(lle_dir, Path(tmp) / "img", program)
            wav = Path(tmp) / "out.wav"
            cmd = lle_command(binary, image, keys, seconds, wav)
            run_render(cmd, timeout=3600)
            rate, x = read_wav(wav)
        # the grid starts at the note, not at the boot
        return rate, x.mean(axis=1)[int(LLE_NOTE_TICK / TICK_RATE * rate) :]

    return render


def search(
    rec: Sequence[int | None],
    candidates: Iterable[tuple[int, ...]],
    render: Callable[[tuple[int, ...]], tuple[int, np.ndarray]],
    step_s: float,
    render_steps: int,
    jobs: int = 4,
) -> list[dict]:
    """One row per candidate, best first: exact share, octave-folded share, offset, keys."""

    def one(keys: tuple[int, ...]) -> dict:
        rate, x = render(keys)
        notes = step_pitches(x, rate, step_s, render_steps)
        share, offset = match(rec, notes)
        return {"keys": list(keys), "exact": share, "class": match(rec, notes, True)[0],
                "offset": offset}  # fmt: skip

    with ThreadPoolExecutor(jobs) as pool:
        rows = list(pool.map(one, candidates))
    return sorted(rows, key=lambda r: (-r["exact"], -r["class"], len(r["keys"]), r["keys"]))


def format_row(row: dict) -> str:
    """One printed result line."""
    head = f"exact {row['exact']:.2f} class {row['class']:.2f}"
    return f"{head} offset {row['offset']:2d} {row['keys']}"


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("program", type=Path)
    ap.add_argument("recording", type=Path, help="WAV of a stretch where the arpeggio is alone")
    ap.add_argument("--from-s", type=float, default=0.0)
    ap.add_argument("--to-s", type=float, default=None)
    ap.add_argument("--step-s", type=float, required=True, help="arpeggio step length")
    ap.add_argument("--lo", type=int, required=True, help="lowest key of the layer's zone")
    ap.add_argument("--hi", type=int, required=True)
    ap.add_argument("--min-keys", type=int, default=1)
    ap.add_argument("--max-keys", type=int, default=3)
    ap.add_argument("--steps", type=int, default=24, help="steps of the recording compared")
    ap.add_argument("--period", type=int, default=16, help="extra rendered steps to align in")
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--ns4", type=Path, default=Path("target/release/ns4"))
    ap.add_argument("--top", type=int, default=10)
    ap.add_argument("--confirm", type=int, default=0, help="render the best N with the LLE too")
    ap.add_argument("--lle-dir", type=Path, help="LLE image directory (local, never committed)")
    ap.add_argument("--lle", type=Path, default=Path("target/release/lle_engine_run"))
    ap.add_argument("--out", type=Path, help="all rows as JSON (keep it out of git)")
    ns = ap.parse_args(argv)
    if ns.confirm and not ns.lle_dir:
        ap.error("--confirm needs --lle-dir")
    rate, x = read_wav(ns.recording)
    end = len(x) if ns.to_s is None else int(ns.to_s * rate)
    mono = x.mean(axis=1)[int(ns.from_s * rate) : end]
    rec = step_pitches(mono, rate, ns.step_s, ns.steps)
    if all(note is None for note in rec):
        ap.error("no step of the recording window has a readable pitch; check --from-s / --to-s")
    total = len(rec) + ns.period
    render = ns4_renderer(ns.ns4, ns.program, (total + 1) * ns.step_s)
    keys = key_sets(ns.lo, ns.hi, ns.max_keys, ns.min_keys)
    rows = search(rec, keys, render, ns.step_s, total, ns.jobs)
    if ns.out:
        ns.out.write_text(json.dumps({"recording": rec, "rows": rows}))
    print(f"{len(rec)} recording steps, {len(rows)} candidates")
    for r in rows[: ns.top]:
        print(format_row(r))
    if ns.confirm:
        best = [tuple(r["keys"]) for r in rows[: ns.confirm]]
        lle = lle_renderer(ns.lle, ns.lle_dir, ns.program, (total + 1) * ns.step_s)
        print("LLE")
        for r in search(rec, best, lle, ns.step_s, total, ns.jobs):
            print(format_row(r))
    return 0


if __name__ == "__main__":
    sys.exit(main())
