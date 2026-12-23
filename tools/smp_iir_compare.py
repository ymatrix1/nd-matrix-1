#!/usr/bin/env python3
"""Compare the LLE's IIR accelerator output with the native Clav filter.

Inputs (local renders, never committed; `docs/research/smp-iir-accelerator.md` s6):

* `LLE/pre.wav` the filter input (LLE tap `DM(0xB2033)`), `LLE/m<mode>.wav` the filter output
  (tap `DM(0xB2053)`) with the row of `<mode>`;
* `NATIVE/nat_{off,on}_<rate>_<case>.wav` from `piano_filter_native`; the cases are `clav0..7`
  (Clavinet, `kEq` 0..7), `gen1..3` (a class 1 sound, Soft, Mid, Bright) and `ep1..5` (a class 2
  sound, `kEq` 1..5).

Both filters are linear, so each one's response is the spectral ratio of its output to its own
input. The script also evaluates the ROM row of the OS update as a third, independent response.

    uv run python tools/smp_iir_compare.py --lle LLE --native NATIVE \
        --code target/fw_unpacked/bank0_CODE.bin --out docs/research/data/smp-iir-clav-compare.csv
"""

from __future__ import annotations

import argparse
import csv
import sys
from pathlib import Path

import numpy as np
from arm_piano_timbre import CLAV_MODES, COEFFS, SECTIONS, rom_row
from smp_tap_report import read_wav_f32

DSP_RATE = 43402.34
# Comparison band. The lower edge is above the note's sub-harmonic noise floor, the upper one
# below the native resampler's images.
GRID = np.geomspace(100.0, 8000.0, 160)
# A frequency is used only when the input holds this fraction of its strongest grid value: the
# ratio of two near-zero spectra is noise.
FLOOR = 1e-3
POINTS = (100, 500, 1000, 3200, 8000)
# `(case, firmware mode)`: the mode the native path picks for that sound class and `kEq` value
# (`timbre_gain::mode_for_class`, `CLAV_MODES`).
CASES = (
    *((f"clav{keq}", mode) for keq, mode in enumerate(CLAV_MODES)),
    *((f"gen{keq}", 0x0F + keq) for keq in (1, 2, 3)),
    *((f"ep{keq}", 0x12 + keq) for keq in (1, 2, 3, 4, 5)),
)


def spectrum(x: np.ndarray, rate: float, freqs: np.ndarray) -> np.ndarray:
    """DTFT of `x` at `freqs` (exact, no bins)."""
    n = np.arange(len(x))
    return np.array([np.dot(x, np.exp(-2j * np.pi * f / rate * n)) for f in freqs])


def response_db(x: np.ndarray, y: np.ndarray, rate: float, freqs: np.ndarray) -> np.ndarray:
    """`20 log10 |Y/X|` of the channel pair summed to mono; NaN where the input is too weak."""
    xs, ys = spectrum(x.sum(axis=1), rate, freqs), spectrum(y.sum(axis=1), rate, freqs)
    weak = np.abs(xs) < FLOOR * np.abs(xs).max()
    with np.errstate(divide="ignore", invalid="ignore"):
        db = 20.0 * np.log10(np.abs(ys) / np.abs(xs))
    db[weak] = np.nan
    return db


def rom_response_db(row: list[int], freqs: np.ndarray, rate: float = DSP_RATE) -> np.ndarray:
    """Response of a 55 word ROM row (`b0, b1, a1, b2, a2` per section) at `freqs`."""
    words = np.array(row, dtype="<u4").view("<f4").astype(float).reshape(SECTIONS, COEFFS)
    z = np.exp(-2j * np.pi * freqs / rate)
    h = np.ones(len(freqs), dtype=complex)
    for b0, b1, a1, b2, a2 in words:
        h *= (b0 + b1 * z + b2 * z**2) / (1.0 - a1 * z - a2 * z**2)
    return 20.0 * np.log10(np.abs(h))


def cascade(x: np.ndarray, row: list[int]) -> np.ndarray:
    """`x` (one channel) through the sections of a ROM row, at the DSP rate."""
    words = np.array(row, dtype="<u4").view("<f4").astype(float).reshape(SECTIONS, COEFFS)
    y = [float(v) for v in x]
    for b0, b1, a1, b2, a2 in words.tolist():
        x1 = x2 = y1 = y2 = 0.0
        for n, v in enumerate(y):
            out = b0 * v + b1 * x1 + b2 * x2 + a1 * y1 + a2 * y2
            x2, x1, y2, y1 = x1, v, y1, out
            y[n] = out
    return np.array(y)


def rel_error(pre: np.ndarray, post: np.ndarray, row: list[int]) -> float:
    """RMS of `cascade(pre) - post` over the RMS of `post`, both channels.

    Raises `ValueError` when `post` cannot be a reference: empty, not finite or silent.
    """
    if post.size == 0 or not np.isfinite(post).all() or not np.any(post):
        raise ValueError("the filtered output is empty, not finite or silent")
    model = np.stack([cascade(pre[:, c], row) for c in range(pre.shape[1])], axis=1)
    return float(np.sqrt(np.mean((model - post) ** 2) / np.mean(post**2)))


def stats(diff: np.ndarray) -> tuple[float, float]:
    """`(median, max)` of the absolute differences, NaN ignored."""
    d = np.abs(diff[~np.isnan(diff)])
    return float(np.median(d)), float(d.max())


def load(path: Path) -> tuple[int, np.ndarray]:
    return read_wav_f32(path.read_bytes())


def compare(lle: Path, native: Path, code: bytes) -> list[dict[str, object]]:
    """One row per entry of `CASES`."""
    _, pre = load(lle / "pre.wav")
    points = np.array(POINTS, dtype=float)
    rows = []
    for case, mode in CASES:
        _, post = load(lle / f"m{mode}.wav")
        h_lle = response_db(pre, post, DSP_RATE, GRID)
        rom = rom_response_db(rom_row(code, mode), GRID)
        row: dict[str, object] = {"case": case, "mode": f"{mode:#x}"}
        row["lle_vs_rom_median_db"], row["lle_vs_rom_max_db"] = stats(h_lle - rom)
        for rate in (43402, 48000):
            r, off = load(native / f"nat_off_{rate}_{case}.wav")
            _, on = load(native / f"nat_on_{rate}_{case}.wav")
            h = response_db(off, on, r, GRID)
            median, peak = stats(h - h_lle)
            row[f"native{rate}_median_db"], row[f"native{rate}_max_db"] = median, peak
            if rate == 48000:
                at = response_db(off, on, r, points)
        for f, a, b in zip(POINTS, response_db(pre, post, DSP_RATE, points), at, strict=True):
            row[f"lle_{f}hz_db"], row[f"native48000_{f}hz_db"] = float(a), float(b)
        rows.append(row)
    return rows


def format_value(v: object) -> object:
    return f"{v:.4f}" if isinstance(v, float) else v


def write_csv(rows: list[dict[str, object]], out: Path) -> None:
    with out.open("w", newline="", encoding="utf-8") as fh:
        fh.write("# tools/smp_iir_compare.py; docs/research/smp-iir-accelerator.md. dB.\n")
        w = csv.DictWriter(fh, fieldnames=list(rows[0]), lineterminator="\n")
        w.writeheader()
        w.writerows({k: format_value(v) for k, v in r.items()} for r in rows)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--lle", type=Path)
    ap.add_argument("--native", type=Path)
    ap.add_argument("--code", type=Path, required=True)
    ap.add_argument("--out", type=Path)
    ap.add_argument(
        "--rel",
        nargs=3,
        metavar=("PRE", "POST", "MODE"),
        help="only print the relative RMS error of POST against the row of MODE applied to PRE",
    )
    ns = ap.parse_args(argv)
    if ns.rel:
        pre, post = (load(Path(p))[1] for p in ns.rel[:2])
        mode = int(ns.rel[2], 0)
        print(f"{rel_error(pre, post, rom_row(ns.code.read_bytes(), mode)):.1e}")
        return 0
    if ns.lle is None or ns.native is None or ns.out is None:
        ap.error("--lle, --native and --out are required without --rel")
    rows = compare(ns.lle, ns.native, ns.code.read_bytes())
    write_csv(rows, ns.out)
    for r in rows:
        print({k: format_value(v) for k, v in r.items()})
    return 0


if __name__ == "__main__":
    sys.exit(main())
