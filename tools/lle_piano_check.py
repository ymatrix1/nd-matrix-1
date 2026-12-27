#!/usr/bin/env python3
"""Pitch and level of LLE piano renders against native renders of the same keys (`ns4-lle4`).

Both directories hold one WAV per key, `n<midi>.wav`, or per velocity at key 60, `v<vel>.wav`,
each with one note held over the measured window. Each file is read at the rate in its own header
(the LLE writes 43,402 Hz, `ns4 render-patch` 48,000 Hz). The level column is in DAC terms: the
LLE host WAV is 6.02 dB under the DAC word. Procedure and results:
`docs/research/lle-piano-pitch-level.md`.

    python tools/lle_piano_check.py --lle DIR --native DIR [--from 0.55] [--to 1.35]
"""

from __future__ import annotations

import argparse
import math
import re
from pathlib import Path

import numpy as np
from dsm_partials import read_wav_any

# ASSUMED (analysis choices, not instrument constants): the fundamental is searched within two
# octaves of the played key; the first autocorrelation peak above 0.9 of the best gives the
# octave, the interpolated FFT peak within 3 % of it the frequency. The tests recover
# known tones within 0.5 cents (`test_lle_piano_check.py`).
FIRST_PEAK = 0.9
NEAR = 0.03
NFFT = 1 << 20
NAME = re.compile(r"^([nv])(\d+)\.wav$")
# VERIFIED: an LLE host WAV holds the FX core 1 master words `x`, the DAC word is `fix(clip(2x))`,
# and a native render is already a DAC fraction (`lle-amp-stage.md` addendum 6, s19). Checked by
# `test_the_lle_host_is_read_in_dac_terms`.
HOST_TO_DAC_DB = 20.0 * math.log10(2.0)


def fundamental(x: np.ndarray, rate: float, expect: float) -> float:
    """Fundamental of `x` in Hz, searched around the frequency `expect`."""
    x = x - x.mean()
    ac = np.fft.irfft(np.abs(np.fft.rfft(x, 2 * len(x))) ** 2)
    lo, hi = int(rate / (expect * 4)), min(int(rate / (expect / 4)), len(x) - 1)
    seg = ac[lo:hi]
    peaks = [i for i in range(1, len(seg) - 1) if seg[i - 1] < seg[i] >= seg[i + 1]]
    if not peaks:
        raise ValueError("no periodicity found")
    best = max(seg[i] for i in peaks)
    coarse = rate / (lo + next(i for i in peaks if seg[i] > FIRST_PEAK * best))
    mag = np.abs(np.fft.rfft(x * np.hanning(len(x)), NFFT))
    bin_hz = rate / NFFT
    lo_bin, hi_bin = int(coarse * (1 - NEAR) / bin_hz), int(coarse * (1 + NEAR) / bin_hz) + 1
    k = lo_bin + int(np.argmax(mag[lo_bin:hi_bin]))
    # parabola through the log magnitudes: the bin alone is 1.7 cents wide at 41 Hz
    a, b, c = np.log(mag[k - 1 : k + 2] + 1e-30)
    return float((k + 0.5 * (a - c) / (a - 2 * b + c)) * bin_hz)


def measure(path: Path, key: int, start: float, end: float) -> tuple[float, float] | None:
    """`(cents from equal temperament, RMS in dBFS)` of the window; `None` when it is silent."""
    rate, data = read_wav_any(path)
    x = np.asarray(data, dtype=float)
    if x.ndim == 2:
        x = x.mean(axis=1)
    x = x[int(start * rate) : int(end * rate)]
    if not len(x) or not np.abs(x).max() > 0:
        return None
    expect = 440.0 * 2.0 ** ((key - 69) / 12.0)
    cents = 1200.0 * math.log2(fundamental(x, rate, expect) / expect)
    return cents, 20.0 * math.log10(float(np.sqrt(np.mean(x * x))))


def compare(
    lle: Path, native: Path, start: float, end: float, gain_db: float = HOST_TO_DAC_DB
) -> list[dict]:
    """One row per `n<key>.wav` / `v<velocity>.wav` present in both directories.

    `gain_db` is added to the LLE level (host WAV to DAC by default)."""
    rows = []
    names = [m for p in lle.iterdir() if (m := NAME.match(p.name)) and (native / p.name).is_file()]
    for m in sorted(names, key=lambda m: (m[1], int(m[2]))):
        key = int(m[2]) if m[1] == "n" else 60
        a = measure(lle / m.string, key, start, end)
        b = measure(native / m.string, key, start, end)
        row = {"name": m.string[:-4], "lle": a, "native": b, "cents": None, "level_db": None}
        if a and b:
            row.update(cents=a[0] - b[0], level_db=a[1] + gain_db - b[1])
        rows.append(row)
    return rows


def markdown(rows: list[dict]) -> str:
    out = ["| File | Native cents | LLE cents | LLE minus native, cents | Level, dB |"]
    out.append("|---|---:|---:|---:|---:|")
    for r in rows:
        if r["cents"] is None:
            out.append(f"| {r['name']} | silent | | | |")
            continue
        out.append(
            f"| {r['name']} | {r['native'][0]:+.1f} | {r['lle'][0]:+.1f} "
            f"| {r['cents']:+.1f} | {r['level_db']:+.1f} |"
        )
    return "\n".join(out)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--lle", type=Path, required=True)
    ap.add_argument("--native", type=Path, required=True)
    ap.add_argument("--from", dest="start", type=float, default=0.55, help="window start, s")
    ap.add_argument("--to", dest="end", type=float, default=1.35, help="window end, s")
    ap.add_argument(
        "--lle-gain-db",
        type=float,
        default=HOST_TO_DAC_DB,
        help="added to the LLE level; 0 compares the raw files",
    )
    args = ap.parse_args(argv)
    rows = compare(args.lle, args.native, args.start, args.end, args.lle_gain_db)
    if not rows:
        raise SystemExit("no matching n<key>.wav or v<velocity>.wav files")
    print(markdown(rows))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
