#!/usr/bin/env python3
"""Reads the channel ratio of the Unison voices out of a full-machine run (`lle_engine_run`).

Each case is one factory program edited to a single synth layer with the given oscillator, Unison 1,
filter, envelopes-to-pitch, vibrato, LFO and effects off. One note is held; the two detuned voices
(+-2 cents) are picked out of the stereo output at a few harmonics and the level of the weaker
channel over the stronger one is written. Numbers only, never firmware bytes (D20, D128). Reading:
`docs/research/synth-unison-pan-lle.md`.

    python tools/synth_unison_pan_lle.py --runner target/release/lle_engine_run \
        --ns4 target/release/ns4 --lle-dir DIR --work W \
        --template "factory/Program/Bank A/Smooth Lead.ns4p" \
        --out docs/research/data/synth-unison-pan-lle.csv
"""

from __future__ import annotations

import argparse
import csv
import json
import os
import struct
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).parent))
import synth_voice_stage as vs

NOTE_ON = 1500
TICKS = 40000
START_S = 0.2
CENTS = 2.0
# (name, osc_type, osc_category, osc_wave, waveform, MIDI note, harmonics)
CASES = (
    ("pure_sine", 0, 0, 0, "Sine", 96, (1,)),
    ("pure_triangle", 0, 0, 1, "Triangle", 72, (3, 5, 7)),
    ("pure_saw", 0, 0, 2, "Saw", 60, (8, 12, 16)),
    ("pure_square", 0, 0, 3, "Pulse", 60, (7, 11, 15)),
    ("wave_0_0", 3, 0, 0, "Saw", 96, (1, 2, 3)),
    ("cat1", 0, 1, 0, "Saw", 60, (8, 12, 16)),
    ("cat2", 0, 2, 0, "Saw", 60, (8, 12, 16)),
    ("shape_triangle", 0, 3, 0, "Triangle", 72, (3, 5, 7)),
    ("shape_pulse", 0, 3, 2, "Pulse", 60, (7, 11, 15)),
    ("sub", 0, 4, 0, "Sine", 96, (1,)),
    ("cat5", 0, 5, 0, "SuperSaw", 60, (8, 12, 16)),
    ("cat6", 0, 6, 0, "SuperSaw", 60, (8, 12, 16)),
)
FIELDS = ("case", "harmonic", "side", "strong_channel", "weak_over_strong")


def edit(program: dict, case: tuple) -> dict:
    """The case's single-layer patch from a decoded program."""
    _, osc_type, category, wave, waveform, _, _ = case
    layer = program["synth"]["layer_a"]
    layer.update(
        osc_mode="Wavetable" if osc_type == 3 else "Analog",
        waveform=waveform,
        osc_type=osc_type,
        osc_category=category,
        osc_wave=wave,
        unison=1,
        filter_on=False,
        filter_drive=0.0,
        vibrato_mode=0,
        vibrato_amount=0.0,
        lfo_amount=0.0,
        osc_env_amount=0.0,
        glide=0.0,
        mono=False,
    )
    fx = program["synth"]["fx_a"]
    for name in list(fx):
        if name.endswith("_enabled"):
            fx[name] = False
    return program


def read_wav(data: bytes) -> tuple[np.ndarray, int]:
    """(frames x 2, rate) of a float32 or PCM16 stereo WAV."""
    at = data.index(b"fmt ") + 8
    kind, channels, rate = struct.unpack("<HHI", data[at : at + 8])
    bits = struct.unpack("<H", data[at + 14 : at + 16])[0]
    at = data.index(b"data") + 8
    size = struct.unpack("<I", data[at - 4 : at])[0]
    raw = data[at : at + size]
    if kind == 3:
        x = np.frombuffer(raw, "<f4").astype(float)
    elif bits == 16:
        x = np.frombuffer(raw, "<i2") / 32768.0
    else:
        raise ValueError(f"unsupported WAV: format {kind}, {bits} bits")
    return x.reshape(-1, channels), rate


def partner_ratios(x: np.ndarray, rate: float, f0: float, harmonics: tuple) -> list[tuple]:
    """(harmonic, side, strong channel, weak / strong) of the voices `CENTS` below and above."""
    n = len(x)
    seg = x * np.hanning(n)[:, None]
    t = np.arange(n) / rate
    out = []
    for h in harmonics:
        for sign, side in ((-1, "below"), (1, "above")):
            centre = f0 * h * 2 ** (sign * CENTS / 1200)
            # half the distance to the other voice bounds the search
            half = f0 * h * (2 ** (CENTS / 1200) - 1) * 0.9
            grid = np.linspace(centre - half, centre + half, 81)
            mags = np.abs(np.exp(-2j * np.pi * np.outer(grid, t)) @ seg)
            left, right = mags[mags.max(axis=1).argmax()]
            strong = "left" if left > right else "right"
            out.append((h, side, strong, float(min(left, right) / max(left, right))))
    return out


def note_hz(note: int) -> float:
    return 440.0 * 2 ** ((note - 69) / 12)


def run_case(ns: argparse.Namespace, case: tuple) -> list[dict]:
    name, note, harmonics = case[0], case[5], case[6]
    d = ns.work / name
    d.mkdir(parents=True, exist_ok=True)
    ns4 = [str(ns.ns4), "convert"]
    subprocess.run(
        [*ns4, str(ns.template), "--to-json", str(d / "base.json")], check=True, capture_output=True
    )
    program = edit(json.loads((d / "base.json").read_text()), case)
    (d / "case.json").write_text(json.dumps(program))
    patch = d / "case.ns4p"
    cmd = [*ns4, str(d / "case.json"), "--to-ns4p", str(patch), "--template", str(ns.template)]
    subprocess.run(cmd, check=True, capture_output=True)
    vs.build_world(d / "world", ns.lle_dir, patch)
    wav = d / "out.wav"
    cmd = [str(ns.runner), "--dir", str(d / "world"), "--runs", "1", "--keep-boot-ports"]
    cmd += ["--volume", "127", "--note-on", f"{NOTE_ON}:{note}:100", "--fx-reverb", "off"]
    cmd += ["--fx-routing", "firmware", "--master-clock", "--ticks", str(TICKS), "--wav", str(wav)]
    env = {**os.environ, "NS4_LLE_FIR_ACCEL": "1"}
    subprocess.run(cmd, check=True, capture_output=True, env=env)
    x, rate = read_wav(wav.read_bytes())
    x = x[int(START_S * rate) :]
    rows = partner_ratios(x, rate, note_hz(note), harmonics)
    return [
        {
            "case": name,
            "harmonic": h,
            "side": side,
            "strong_channel": strong,
            "weak_over_strong": f"{ratio:.4f}",
        }
        for h, side, strong, ratio in rows
    ]


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    for name in ("runner", "ns4", "lle-dir", "template", "work", "out"):
        ap.add_argument(f"--{name}", type=Path, required=True)
    ap.add_argument("--jobs", type=int, default=3)
    ns = ap.parse_args(argv)
    with ThreadPoolExecutor(ns.jobs) as pool:
        rows = [r for case in pool.map(lambda c: run_case(ns, c), CASES) for r in case]
    with ns.out.open("w", newline="") as f:
        w = csv.DictWriter(f, FIELDS, lineterminator="\n")
        w.writeheader()
        w.writerows(rows)
    print(f"{ns.out}: {len(rows)} rows")
    return 0


if __name__ == "__main__":
    sys.exit(main())
