#!/usr/bin/env python3
"""Pitch offset in semitones between two renders, each read at the rate in its own WAV header.

The LLE writes its WAVs at the DSP frame rate (43,402.34 Hz), the native `ns4` renders are at
48,000 Hz by default. An analysis that assumes one rate for both reads the LLE
`12 log2(48000 / 43402) = 1.74` semitones sharp (OQ98).

    python tools/wav_pitch_offset.py REFERENCE.wav OTHER.wav [--from S] [--to S]

A positive offset means OTHER sounds higher than REFERENCE.
"""

from __future__ import annotations

import argparse
from pathlib import Path

import numpy as np
from dsm_partials import read_wav_any

# ASSUMED (analysis choices, not instrument constants): a 0.05 semitone log-frequency grid from
# MIDI note 36 to 120, a search of +-4 semitones and a 2^18 point FFT. `test_wav_pitch_offset.py`
# recovers known offsets within one grid step.
STEP = 0.05
GRID = np.arange(36.0, 120.0, STEP)
MAX_LAG = 80
NFFT = 1 << 18


def log_spectrum(x: np.ndarray, rate: float) -> np.ndarray:
    """Zero-mean square-root magnitude of `x` on the semitone grid."""
    mag = np.abs(np.fft.rfft(x * np.hanning(len(x)), NFFT))
    freqs = np.fft.rfftfreq(NFFT, 1.0 / rate)
    v = np.sqrt(np.interp(440.0 * 2.0 ** ((GRID - 69.0) / 12.0), freqs, mag))
    return v - v.mean()


def offset(a: np.ndarray, rate_a: float, b: np.ndarray, rate_b: float) -> tuple[float, float]:
    """`(semitones b is above a, normalized correlation at that shift)`."""
    sa, sb = log_spectrum(a, rate_a), log_spectrum(b, rate_b)
    norm = np.linalg.norm(sa) * np.linalg.norm(sb)
    if norm == 0.0:
        raise ValueError("silent input")
    scores = [np.dot(sa, np.roll(sb, -k)) / norm for k in range(-MAX_LAG, MAX_LAG + 1)]
    best = int(np.argmax(scores))
    return (best - MAX_LAG) * STEP, float(scores[best])


def window(path: Path, start: float, end: float) -> tuple[np.ndarray, int]:
    """Mono mix of the seconds `start..end` of a WAV, and its header rate."""
    rate, data = read_wav_any(path)
    x = np.asarray(data, dtype=float)
    if x.ndim == 2:
        x = x.mean(axis=1)
    return x[int(start * rate) : int(end * rate)], rate


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("reference", type=Path)
    ap.add_argument("other", type=Path)
    ap.add_argument("--from", dest="start", type=float, default=0.08, help="seconds")
    ap.add_argument("--to", dest="end", type=float, default=0.38, help="seconds")
    ns = ap.parse_args(argv)
    a, rate_a = window(ns.reference, ns.start, ns.end)
    b, rate_b = window(ns.other, ns.start, ns.end)
    semitones, corr = offset(a, rate_a, b, rate_b)
    print(f"{semitones:+.2f} st  corr {corr:.2f}  rates {rate_a} {rate_b}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
