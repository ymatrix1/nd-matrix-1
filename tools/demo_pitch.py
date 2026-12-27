#!/usr/bin/env python3
"""Pitch of a demo recording against a render of the same samples, in cents.

    python tools/demo_pitch.py recording.wav render.wav --window 1.2:3.7 [--render-start 0.2]

Each window is a held chord in the recording; `render.wav` is one `ns4 render-patch` of the same
notes on the same program (one `--pair render.wav=from:to` per further chord). Spectral peaks of
the two are matched within `MATCH_CENTS` and the median difference of the matched partials is
printed. Sample tuning cancels, so what is left is the recorder's clock, the instrument's master
tune, its audio clock against `F` and the error of our own pitch law
(docs/research/audio-clock.md section 10). Only numbers are printed (D20).
"""

from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path

import numpy as np

NFFT = 1 << 20
#: Largest difference for two peaks to be taken as the same partial.
MATCH_CENTS = 12.0
#: Partials used: peaks of the recording within this many dB of its strongest one.
REC_FLOOR_DB = -16.0
RENDER_FLOOR_DB = -36.0
BAND_HZ = (60.0, 3000.0)
#: Two peaks closer than this are one.
GUARD_HZ = 2.5


def read_wav_mono(path: Path) -> tuple[int, np.ndarray]:
    """`(sample rate, mono float samples)` of a 16 or 24 bit PCM or 32 bit float WAV."""
    data = Path(path).read_bytes()
    if data[:4] != b"RIFF" or data[8:12] != b"WAVE":
        raise ValueError(f"{path}: not a WAV file")
    at, fmt = 12, None
    while at + 8 <= len(data):
        tag, size = data[at : at + 4], struct.unpack_from("<I", data, at + 4)[0]
        body = data[at + 8 : at + 8 + size]
        if tag == b"fmt ":
            fmt = struct.unpack_from("<HHIIHH", body)
        elif tag == b"data" and fmt:
            kind, channels, rate, bits = fmt[0], fmt[1], fmt[2], fmt[5]
            if bits == 16:
                x = np.frombuffer(body, "<i2") / 32768.0
            elif bits == 24:
                b = np.frombuffer(body, np.uint8).reshape(-1, 3).astype(np.int32)
                v = b[:, 0] | b[:, 1] << 8 | b[:, 2] << 16
                x = np.where(v >= 1 << 23, v - (1 << 24), v) / float(1 << 23)
            elif kind == 3 and bits == 32:
                x = np.frombuffer(body, "<f4").astype(np.float64)
            else:
                raise ValueError(f"{path}: unsupported format {kind} with {bits} bits")
            return rate, x.reshape(-1, channels).mean(axis=1)
        at += 8 + size + (size & 1)
    raise ValueError(f"{path}: no audio data")


def peaks(x: np.ndarray, rate: int, floor_db: float) -> list[tuple[float, float]]:
    """`(Hz, dB under the strongest)` of the spectral peaks, parabolic refinement."""
    spec = np.abs(np.fft.rfft(x * np.blackman(len(x)), NFFT))
    level = 20.0 * np.log10(spec + 1e-12)
    lo, hi = (int(f * NFFT / rate) for f in BAND_HZ)
    level -= level[lo:hi].max()
    guard = int(GUARD_HZ * NFFT / rate)
    out = []
    for k in range(lo, hi):
        if level[k] > floor_db and level[k] == level[k - guard : k + guard].max():
            a, b, c = level[k - 1 : k + 2]
            shift = 0.5 * (a - c) / (a - 2.0 * b + c) if a - 2.0 * b + c else 0.0
            out.append(((k + shift) * rate / NFFT, float(b)))
    return out


def match_cents(rec: list[tuple[float, float]], ren: list[tuple[float, float]]) -> list[float]:
    """Cents of each recording peak over its nearest render peak, unmatched ones left out."""
    out = []
    for f, _ in rec:
        near = [1200.0 * np.log2(f / g) for g, _ in ren]
        if near and abs(best := min(near, key=abs)) < MATCH_CENTS:
            out.append(float(best))
    return out


def window_cents(
    recording: Path, render: Path, window: tuple[float, float], render_start: float
) -> list[float]:
    rate, x = read_wav_mono(recording)
    render_rate, y = read_wav_mono(render)
    a, b = window
    rec = x[int(a * rate) : int(b * rate)]
    ren = y[int(render_start * render_rate) : int((render_start + b - a) * render_rate)]
    return match_cents(peaks(rec, rate, REC_FLOOR_DB), peaks(ren, render_rate, RENDER_FLOOR_DB))


def parse_window(text: str) -> tuple[float, float]:
    a, b = (float(v) for v in text.split(":"))
    if b <= a:
        raise argparse.ArgumentTypeError(f"empty window {text}")
    return a, b


def parse_pair(text: str) -> tuple[Path, tuple[float, float]]:
    render, window = text.rsplit("=", 1)
    return Path(render), parse_window(window)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("recording")
    ap.add_argument("--pair", type=parse_pair, action="append", required=True, metavar="WAV=A:B")
    ap.add_argument("--render-start", type=float, default=0.2)
    args = ap.parse_args(argv)
    total: list[float] = []
    for render, window in args.pair:
        cents = window_cents(Path(args.recording), render, window, args.render_start)
        total += cents
        median = f"{np.median(cents):+.2f}" if cents else "none"
        print(f"{window[0]:g}:{window[1]:g}  {len(cents)} partials, median {median} cent")
    if not total:
        return 1
    q1, q2, q3 = np.percentile(total, [25, 50, 75])
    print(f"all  {len(total)} partials, median {q2:+.2f} cent, quartiles {q1:+.2f} {q3:+.2f}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
