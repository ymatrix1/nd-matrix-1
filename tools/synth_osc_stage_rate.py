#!/usr/bin/env python3
"""Measures the native saw, pulse and triangle against the LLE above 9 kHz.

``probe`` builds bare oscillator programs from one factory program, renders each natively (default
and ``--synth-osc-stage-rate``) and in the LLE, and writes harmonic levels, the 9 to 18 kHz share
and the share of power off the harmonic series. ``air`` compares that share over the programs of two
``lle_full_census.py`` work directories.

    python tools/synth_osc_stage_rate.py probe --base BASE.ns4p --lle-dir DIR --work W --out x.csv
    python tools/synth_osc_stage_rate.py air --default W1 --switch W2 --out y.csv

``BASE.ns4p`` is the factory program ``Smooth Lead``; ``DIR`` the LLE image directory
(``docs/research/synth-osc-stage-rate.md``). ``W`` holds vendor-derived audio: keep it out of git.
"""

from __future__ import annotations

import argparse
import csv
import json
import subprocess
import sys
import zipfile
from pathlib import Path

import numpy as np

#: name -> (waveform of the converter, ANALOG category 0 wave)
WAVES = {"sine": ("Sine", 0), "tri": ("Triangle", 1), "saw": ("Saw", 2), "square": ("Pulse", 3)}
#: (name of the run, wave, layer octave, MIDI note)
CASES = [(w, w, 0, 60) for w in WAVES] + [
    (f"saw{n + 12}", "saw", 1, n) for n in (84, 101, 104, 108)
]
SWITCH = "--synth-osc-stage-rate"
HARMONICS = (1, 2, 3, 9, 19, 35, 49, 61, 65)
MORPH_OFF = {"wheel": 0.0, "aftertouch": 0.0, "ctrl_pedal": 0.0}


def bare(program: dict, wave: str, octave: int) -> dict:
    """``program`` (``ns4 convert --to-json``) with layer A a bare oscillator."""
    out = json.loads(json.dumps(program))
    waveform, index = WAVES[wave]
    out["synth"]["layer_a"].update(
        osc_mode="Analog",
        waveform=waveform,
        osc_category=0,
        osc_wave=index,
        wave_id=index,
        osc_type=0,
        octave=octave,
        filter_on=False,
        filter_env_amount=0.0,
        osc_env_amount=0.0,
        lfo_amount=0.0,
        lfo_amount_morph=MORPH_OFF,
        filter_cutoff_morph=MORPH_OFF,
        vibrato_mode=0,
        unison=0,
        glide=0.0,
        mono=False,
    )
    return out


def spectrum(x: np.ndarray, rate: float, size: int = 1 << 18) -> tuple[np.ndarray, np.ndarray]:
    """Frequencies and Hann-windowed amplitudes (a full scale sine reads 1)."""
    window = np.hanning(len(x))
    return np.fft.rfftfreq(size, 1 / rate), np.abs(np.fft.rfft(x * window, size)) / (
        window.sum() / 2
    )


def band_share_db(f: np.ndarray, s: np.ndarray, lo: float = 9000.0, hi: float = 18000.0) -> float:
    """Power from ``lo`` to ``hi`` against the power above 30 Hz."""
    p = s**2
    return float(10 * np.log10(p[(f >= lo) & (f < hi)].sum() / p[f > 30].sum() + 1e-30))


def harmonic_db(f: np.ndarray, s: np.ndarray, f0: float, k: int) -> float:
    """Peak level of harmonic ``k`` of ``f0``."""
    near = (f > k * f0 * 0.995 - 4) & (f < k * f0 * 1.005 + 4)
    return float(20 * np.log10(s[near].max() + 1e-12))


def off_series_db(f: np.ndarray, s: np.ndarray, f0: float, half_width: float = 30.0) -> float:
    """Power further than ``half_width`` Hz from every harmonic of ``f0`` (aliases), above 30 Hz."""
    p = s**2
    off = (f > 30) & (np.abs(f - f0 * np.round(f / f0)) > half_width)
    off |= (f > 30) & (f < f0 / 2)
    return float(10 * np.log10(p[off].sum() / p[f > 30].sum() + 1e-30))


def read_wav(path: Path) -> tuple[np.ndarray, float]:
    """The mean of both channels of a 32 bit float stereo WAV of the harness."""
    raw = path.read_bytes()
    rate = int.from_bytes(raw[24:28], "little")
    data = np.frombuffer(raw[44:], "<f4").reshape(-1, 2)
    return data.mean(axis=1).astype(float), float(rate)


def cut(x: np.ndarray, rate: float, start: float, end: float) -> np.ndarray:
    return x[int(start * rate) : int(end * rate)]


def probe(ns: argparse.Namespace) -> int:  # pragma: no cover - needs the local firmware
    import lle_full_census as census

    work = ns.work.resolve()
    work.mkdir(parents=True, exist_ok=True)
    ns4 = ns.bin.resolve() / "ns4"
    base = work / "base.json"
    subprocess.run([ns4, "convert", ns.base, "--to-json", base], check=True)
    rows = []
    for name, wave, octave, note in CASES:
        edited, program = work / f"{name}.json", work / f"{name}.ns4p"
        edited.write_text(json.dumps(bare(json.loads(base.read_text()), wave, octave)))
        subprocess.run(
            [ns4, "convert", edited, "--to-ns4p", program, "--template", ns.base], check=True
        )
        bank = work / f"{name}.ns4b"
        with zipfile.ZipFile(bank, "w") as z:
            z.write(program, f"Program/Bank A/{name}.ns4p")
        script = [f"{census.NOTE_ON}:on:{note}:100", f"{census.NOTE_OFF}:off:{note}"]
        wavs = {}
        for side, extra in (("default", []), ("switch", [SWITCH])):
            out = work / name / side
            cmd = census.native_command(
                ns.bin.resolve() / "lle_census_native", bank, out, 1, None, script
            )
            subprocess.run([*cmd, *extra], check=True)
            row = census.load_index(out)[0]
            wavs[side] = census.paths(out, row["slug"], "dry")[0].parent.parent / "native"
            wavs[side] /= f"{row['slug']}.dry.wav"
        out = work / name / "default"
        row = census.load_index(out)[0]
        result = census.run_oracle(
            out,
            ns.lle_dir.resolve(),
            ns.bin.resolve() / "lle_engine_run",
            row,
            "dry",
            script=script,
        )
        if result["rc"] != 0:
            raise SystemExit(f"{name}: {result.get('error')}")
        wavs["lle"] = census.paths(out, row["slug"], "dry")[0]
        f0 = 440 * 2 ** ((note + 12 * octave - 69) / 12)
        for side, path in wavs.items():
            x, rate = read_wav(path)
            f, s = spectrum(cut(x, rate, 0.10, 0.38), rate)
            levels = [
                f"{harmonic_db(f, s, f0, k):.1f}" if k * f0 < 0.45 * rate else "" for k in HARMONICS
            ]
            air, alias = band_share_db(f, s), off_series_db(f, s, f0)
            rows.append([name, f"{f0:.0f}", side, *levels, f"{air:.1f}", f"{alias:.1f}"])
    with ns.out.open("w", newline="") as fh:
        w = csv.writer(fh, lineterminator="\n")
        head = ["case", "f0_hz", "side", *[f"h{k}_dbfs" for k in HARMONICS]]
        w.writerow([*head, "air_db", "off_series_db"])
        w.writerows(rows)
    return 0


def air(ns: argparse.Namespace) -> int:  # pragma: no cover - needs the census work directories
    import lle_full_census as census

    rows = []
    for row in census.load_index(ns.default):
        slug = row["slug"]
        values = []
        for work, side in ((ns.default, "lle"), (ns.default, "native"), (ns.switch, "native")):
            x, rate = read_wav(work / side / f"{slug}.dry.wav")
            values.append(band_share_db(*spectrum(cut(x, rate, 0.05, 0.38), rate)))
        rows.append([slug, *[f"{v:.1f}" for v in values]])
    with ns.out.open("w", newline="") as fh:
        w = csv.writer(fh, lineterminator="\n")
        w.writerow(["slug", "lle_air_db", "native_air_db", "switch_air_db"])
        w.writerows(sorted(rows))
    return 0


def parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("probe")
    p.add_argument("--base", type=Path, required=True)
    p.add_argument("--lle-dir", type=Path, required=True)
    p.add_argument("--work", type=Path, required=True)
    p.add_argument("--bin", type=Path, default=Path("target/release"))
    p.add_argument("--out", type=Path, required=True)
    a = sub.add_parser("air")
    a.add_argument("--default", type=Path, required=True)
    a.add_argument("--switch", type=Path, required=True)
    a.add_argument("--out", type=Path, required=True)
    return ap


def main(argv: list[str] | None = None) -> int:
    ns = parser().parse_args(argv)
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    return probe(ns) if ns.cmd == "probe" else air(ns)


if __name__ == "__main__":
    raise SystemExit(main())
