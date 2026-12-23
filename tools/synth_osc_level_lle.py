#!/usr/bin/env python3
"""Level of each ANALOG oscillator wave, native engine against the firmware emulation.

`synth_wave_variants` writes one program per wave with its native renders. `render` plays the same
programs in the emulation (`lle_engine_run`), and `report` prints each native level relative to a
reference wave minus the emulated one, so the constant output gain between the two cancels.

    python tools/synth_osc_level_lle.py render --work DIR --lle-dir LLE --exe lle_engine_run
    python tools/synth_osc_level_lle.py report --work DIR --tags def lle [--open DIR]

`--open` names a run of the same waves with the filter off and adds the level the filter removes.
Method and results: docs/research/synth-osc-level-lle.md.
"""

from __future__ import annotations

import argparse
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))

import lle_census_audio as ca
import lle_full_census as fc

#: Start of the measured window after the held region begins. ASSUMED: past the attack. The census
#: note is 0.33 s long (ticks 1500 to 9500 of 24 kHz), so the window that remains is 103 ms; a
#: detuned wave (MULTI) reads one phase of its beat there.
SKIP_S = 0.2
#: The note of the census, MIDI 60, in Hz.
NOTE_HZ = 261.625_565
FFT = 1 << 18


def held(x: np.ndarray) -> np.ndarray:
    """Mono mean of the measured window of a stereo render."""
    a, b = ca.HELD
    a += round(SKIP_S * ca.RATE)
    return x.mean(axis=1)[a:b]


def level_db(x: np.ndarray) -> float:
    return ca.db(float(np.mean(x * x))) if len(x) else -200.0


def harmonic_db(x: np.ndarray, order: float, f0: float = NOTE_HZ) -> float:
    """Level of harmonic `order` of `f0` relative to the first, in dB (peak within 1.5 %)."""
    mag = np.abs(np.fft.rfft(x * np.hanning(len(x)), FFT))
    freq = np.fft.rfftfreq(FFT, 1.0 / ca.RATE)

    def peak(f: float) -> float:
        return float(mag[(freq > f * 0.985) & (freq < f * 1.015)].max())

    return float(20.0 * np.log10(peak(order * f0) / peak(f0) + 1e-12))


def period_hz(x: np.ndarray) -> float:
    """Fundamental from the first strong autocorrelation peak, 60 to 1200 Hz."""
    x = x - x.mean()
    ac = np.fft.irfft(np.abs(np.fft.rfft(x, 2 * len(x))) ** 2)
    lo, hi = int(ca.RATE / 1200), int(ca.RATE / 60)
    best = ac[lo:hi].max()
    for i in range(lo + 1, hi - 1):
        if ac[i] > 0.9 * best and ac[i] >= ac[i - 1] and ac[i] >= ac[i + 1]:
            return ca.RATE / i
    return 0.0


#: Key of the emulated level beside the native tags; not a legal render tag, so that a tag called
#: `lle` (for `--synth-p lle`) cannot overwrite it.
EMU = "@emulated"


def offsets(levels: dict[str, dict[str, float]], ref: str, tags: list[str]) -> dict[str, list]:
    """`(tag - tag[ref]) - (emulated - emulated[ref])` in dB per slug and tag."""
    return {
        slug: [(v[t] - levels[ref][t]) - (v[EMU] - levels[ref][EMU]) for t in tags]
        for slug, v in levels.items()
    }


def levels_of(work: Path, tags: list[str]) -> dict[str, dict[str, float]]:
    """Held level of the emulated and native renders of every program of a run."""
    out = {}
    for row in fc.load_index(work):
        slug = row["slug"]
        v = {EMU: level_db(held(ca.read_wav(work / "lle" / f"{slug}.dry.wav")))}
        for t in tags:
            v[t] = level_db(held(ca.read_wav(work / "native" / f"{slug}.{t}.wav")))
        out[slug] = v
    return out


def render(args: argparse.Namespace) -> int:
    rows = fc.load_index(args.work)
    with ThreadPoolExecutor(args.jobs) as pool:
        results = pool.map(
            lambda r: (r["slug"], fc.run_oracle(args.work, args.lle_dir, args.exe, r, "dry")),
            rows,
        )
        failed = 0
        for slug, res in results:
            failed += res["rc"] != 0
            print(slug, res["rc"], res.get("error", "")[-200:])
    return 1 if failed else 0


def report(args: argparse.Namespace) -> int:
    levels = levels_of(args.work, args.tags)
    ref = args.ref if args.ref in levels else next(iter(levels))
    off = offsets(levels, ref, args.tags)
    open_levels = levels_of(args.open, args.tags) if args.open else {}
    print(f"native minus emulated, level relative to {ref} (dB): {' '.join(args.tags)}")
    for slug, row in off.items():
        line = f"{slug:10s}" + "".join(f" {v:6.1f}" for v in row)
        x = held(ca.read_wav(args.work / "lle" / f"{slug}.dry.wav"))
        line += f" | emulated {period_hz(x):6.1f} Hz, h2 {harmonic_db(x, 2.0):6.1f} dB"
        if slug in open_levels:
            removed = [levels[slug][t] - open_levels[slug][t] for t in [EMU, *args.tags]]
            line += " | filter " + " ".join(f"{v:6.1f}" for v in removed)
        print(line)
    return 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("render")
    r.add_argument("--work", type=Path, required=True)
    r.add_argument("--lle-dir", type=Path, required=True)
    r.add_argument("--exe", type=Path, required=True)
    r.add_argument("--jobs", type=int, default=4)
    p = sub.add_parser("report")
    p.add_argument("--work", type=Path, required=True)
    p.add_argument("--open", type=Path)
    p.add_argument("--tags", nargs="+", default=["def"])
    p.add_argument("--ref", default="w_0_2_0")
    args = ap.parse_args(argv)
    return render(args) if args.cmd == "render" else report(args)


if __name__ == "__main__":
    raise SystemExit(main())
