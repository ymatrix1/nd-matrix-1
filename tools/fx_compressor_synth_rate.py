#!/usr/bin/env python3
"""The synth layer compressor at the engine rate against the firmware synth row (D1588).

The firmware synth row reads 4 samples at `2 F` per pass; the engine has 2 frames at `F` there.
This measures what that costs on the oracle (`sharc-fxlive`, FX core 1, row `0xB0168`): the gain
trajectory of the row fed the `2 F` signal against the same row fed only every second sample (held
twice), and against the row stepped once per 4 frames (the port without the call rate).

    python tools/fx_compressor_synth_rate.py FX/core1_sram.bin target/bulk/fx_core1.script

Needs the built `sharc-fxlive`, the FX image and a boot script; prints numbers only.
"""

from __future__ import annotations

import argparse
import sys
import tempfile
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fx_compressor_row as row  # noqa: E402
import fx_oracle_live as live  # noqa: E402
import fx_vs_oracle as vs  # noqa: E402

REPO = Path(__file__).resolve().parents[1]
#: silent frames ahead of the signal (the master stage fades in)
LEAD = 12_000


def band(x: np.ndarray, rate: float, top: float) -> np.ndarray:
    """`x` without the content above `top` Hz."""
    spectrum = np.fft.rfft(x)
    spectrum[np.fft.rfftfreq(len(x), 1 / rate) > top] = 0
    return np.fft.irfft(spectrum, len(x))


def signals(frames: int, rate: float) -> dict[str, np.ndarray]:
    """Enveloped test signals sampled at the synth unit rate."""
    rng = np.random.default_rng(3)
    env = np.repeat(0.05 + 0.45 * np.sin(np.arange(frames // 8000 + 1) * 0.9) ** 2, 8000)
    env = env[:frames]
    t = np.arange(frames) / rate
    out = {
        "noise to 5 kHz": band(rng.standard_normal(frames), rate, 5000) * env * 1.5,
        "noise to 20 kHz": band(rng.standard_normal(frames), rate, 20000) * env * 0.7,
    }
    for hz in (220, 1000, 5000, 10000, 15000):
        out[f"sine {hz} Hz"] = env * np.sin(2 * np.pi * hz * t)
    return out


def gain_db(inp: np.ndarray, out: np.ndarray, block: int) -> tuple[np.ndarray, np.ndarray]:
    """Least squares gain in dB and input energy of every `block` samples (no latency)."""
    m = min(len(inp), len(out)) // block * block
    i = inp[:m].reshape(-1, block)
    o = out[:m].reshape(-1, block)
    energy = (i * i).sum(1)
    gain = (i * o).sum(1) / np.maximum(energy, 1e-12)
    return 20 * np.log10(np.abs(gain) + 1e-12), energy


def difference(a: np.ndarray, b: np.ndarray, energy: np.ndarray) -> dict[str, float]:
    """rms, 99th percentile, maximum and mean of `b - a` where the input is not silent."""
    n = min(len(a), len(b), len(energy))
    d = (b[:n] - a[:n])[energy[:n] > 1e-3]
    return {
        "rms": float(np.sqrt((d**2).mean())),
        "p99": float(np.percentile(np.abs(d), 99)),
        "max": float(np.abs(d).max()),
        "mean": float(d.mean()),
    }


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("boot", type=Path)
    ap.add_argument("--amount", type=int, default=127)
    args = ap.parse_args(argv)
    work = Path(tempfile.mkdtemp(prefix="cmpsynth_"))
    words = row.oracle_words(args.boot, args.amount, "image")
    (work / "w.script").write_text(live.script_text(words))

    def run(x: np.ndarray) -> np.ndarray:
        full = np.concatenate([np.zeros(LEAD), np.clip(x, -1, 1)]).astype(np.float32)
        live.write_wav(work / "in.wav", np.stack([full, full], 1))
        vs.run([str(REPO / "target/release/sharc-fxlive"), str(args.image), "--core", "1",
                "--passes", str(len(full) // 4), "--in-wav", str(work / "in.wav"),
                "--script-flat", str(work / "w.script"), "--wav", str(work / "o.wav")])  # fmt: skip
        return live.read_wav(work / "o.wav")[LEAD:, 0]

    rate = 2 * live.FRAME_RATE
    for name, x in signals(int(1.2 * rate) // 4 * 4, rate).items():
        firmware, energy = gain_db(x, run(x), 64)
        held = np.repeat(x[::2], 2)
        new, _ = gain_db(held, run(held), 64)
        old, _ = gain_db(x[::2], run(x[::2]), 32)
        for label, got in (("call rate", new), ("half rate", old)):
            d = difference(firmware, got, energy)
            stats = " ".join(f"{k} {v:6.3f}" for k, v in d.items())
            print(f"{name:>18} {label}: {stats} dB")
    return 0


if __name__ == "__main__":
    sys.exit(main())
