#!/usr/bin/env python3
"""B3 key transient, native renders against the LLE on the same note (D1979).

For the key-down and the key-up it prints the peak 5 ms level in three high bands, in dB under the
held level of the same render (so the unknown absolute scale of the LLE drops out), and checks one
criterion: the `--b3-weight-step on` render is closer to the LLE than the default noise burst in
every band. Passing says the step is nearer than the burst, not that it matches the LLE.

    cargo build --release -p nord-tools --bin lle_layer_solo --bin lle_engine_run
    E="--ticks 72000 --event 1500:on:60:100 --event 48000:off:60"
    P="Program/Bank A/B3 Old Forest.ns4p"
    target/release/lle_layer_solo BK.ns4b "$P" burst $E
    target/release/lle_layer_solo BK.ns4b "$P" step $E --b3-weight-step on
    python tools/lle_layer_parity.py run --work burst --lle-dir DIR --ticks 72000 --note 60 \
        --on 1500 --off 48000
    python tools/lle_b3_click.py --lle burst/lle/X.wav --burst burst/native/X.wav \
        --step step/native/X.wav

`X` is `Bank_A__B3_Old_Forest__organ.dry`; `DIR` and the LLE switches are those of
`docs/research/native-vs-lle-full-sound.md` s6. The WAVs hold vendor-derived audio: keep them out
of the repository (D20, D128). Exit status 1 when the criterion fails.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path
from typing import Sequence

import numpy as np
from wav_stats import read_wav

TICKS_PER_S = 24_000.0
#: ASSUMED: the three bands where the two key clicks differ most from a held B3 note.
BANDS_HZ = ((1500.0, 3000.0), (3000.0, 6000.0), (6000.0, 12000.0))
#: ASSUMED: the shortest window that still holds a full period of the lowest band.
PEAK_S = 0.005
#: ASSUMED: search window around the key event, wide enough for the ARM's message latency.
BEFORE_S, AFTER_S = 0.005, 0.030
#: ASSUMED: the held level starts after the attack and ends before the key-up.
HELD_SKIP_S, HELD_END_S = 0.100, 0.050
FLOOR = 1e-12


def band(x: np.ndarray, rate: int, lo: float, hi: float) -> np.ndarray:
    """`x` with every frequency outside `lo..hi` removed."""
    f = np.fft.rfftfreq(len(x), 1.0 / rate)
    return np.fft.irfft(np.fft.rfft(x) * ((f >= lo) & (f < hi)), len(x))


def peak(x: np.ndarray, rate: int, at_s: float) -> float:
    """Largest 5 ms RMS of `x` that is centred between `at_s - 5 ms` and `at_s + 30 ms`."""
    n = round(PEAK_S * rate)
    power = np.convolve(x**2, np.ones(n) / n, mode="same")
    part = power[round((at_s - BEFORE_S) * rate) : round((at_s + AFTER_S) * rate)]
    return float(np.sqrt(max(part.max(), 0.0)))


def transient(x: np.ndarray, rate: int, on: int, off: int) -> list[float]:
    """Six levels in dB under the held level: key-down per band, then key-up per band."""
    start, end = on / TICKS_PER_S, off / TICKS_PER_S
    held = x[round((start + HELD_SKIP_S) * rate) : round((end - HELD_END_S) * rate)]
    level = float(np.sqrt(np.mean(held**2))) if held.size else 0.0
    if level <= FLOOR:
        raise ValueError("the held note is silent")
    bands = [band(x, rate, lo, hi) for lo, hi in BANDS_HZ]
    return [
        float(20.0 * np.log10(max(peak(y, rate, at) / level, FLOOR)))
        for at in (start, end)
        for y in bands
    ]


def step_is_closer(lle: Sequence[float], burst: Sequence[float], step: Sequence[float]) -> bool:
    """The pass criterion: the step is nearer the LLE than the burst in every band."""
    return all(abs(s - r) < abs(b - r) for r, b, s in zip(lle, burst, step))


def load(path: Path, on: int, off: int) -> list[float]:
    x, rate = read_wav(path.read_bytes())
    return transient(x.mean(axis=1), rate, on, off)


def line(label: str, v: Sequence[float]) -> str:
    down = " / ".join(f"{x:+.1f}" for x in v[:3])
    up = " / ".join(f"{x:+.1f}" for x in v[3:])
    return f"{label:6s} down {down}   up {up}"


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    for name in ("lle", "burst", "step"):
        p.add_argument(f"--{name}", type=Path, required=True)
    p.add_argument("--on", type=int, default=1500)
    p.add_argument("--off", type=int, default=48000)
    ns = p.parse_args(argv)
    rows = {n: load(getattr(ns, n), ns.on, ns.off) for n in ("lle", "burst", "step")}
    for name, values in rows.items():
        print(line(name, values))
    ok = step_is_closer(rows["lle"], rows["burst"], rows["step"])
    print("PASS: the step is closer to the LLE than the burst" if ok else "FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
