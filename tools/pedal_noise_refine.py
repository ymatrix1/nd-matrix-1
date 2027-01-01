#!/usr/bin/env python3
"""Refine the video pedal noise table against the spectrum of the recordings (D1763).

`pedal_noise_fit.py fit` matches the waveform of the partials and the power of the noise at a few
instants. This takes its table and moves every number (partial frequency, decay, amplitude and
phase, noise band levels) by gradient descent until the log magnitude spectra over time, at three
window sizes and weighted towards what is heard, match those of the recording. The table keeps its
shape and size. It needs PyTorch (CPU is enough, about two minutes on four cores):

    python tools/pedal_noise_fit.py fit demo.wav direct.wav --rust $T
    uv run --with torch python tools/pedal_noise_refine.py demo.wav direct.wav --table $T
    cargo fmt --all
"""

from __future__ import annotations

import argparse
import re

import numpy as np
import pedal_noise_fit as fit
import pedal_noise_model as model
from pedal_noise_score import line, score

RATE = 44100
# The spectra are compared at a quarter of the rate: the sounds end near 3 kHz.
DOWN = 4
WINDOWS = (256, 1024, 4096)
STEPS = 800
# How far a partial may move in frequency, Hz.
REACH_HZ = 1.5
# A level below this is the floor of the recording, not the sound.
SILENT = 2e-6


def read_table(source: str) -> dict:
    """`{(event, channel): (partials, bands)}` of a table printed by `fit.rust_table`."""
    out = {}
    pattern = r"const (\w+)_(MID|SIDE): Sound = Sound \{(.*?)\n\};"
    for event, channel, body in re.findall(pattern, source, re.S):
        partials, bands = body.split("bands: &[")
        out[event.lower(), channel.lower()] = (
            [tuple(map(float, p.split(","))) for p in re.findall(r"\(([-\d., \n]+?)\),", partials)],
            [
                (float(hz), tuple(float(v) for v in levels.split(",") if v.strip()))
                for hz, levels in re.findall(r"\(\s*([\d.]+),\s*\[([^\]]+)\],?\s*\)", bands)
            ],
        )
    return out


def heard(f: np.ndarray) -> np.ndarray:
    """Weight of each frequency in the distance: A weighting, floored so that the low strings
    still count, over the square root of the frequency so that each octave counts alike."""
    f2 = f * f + 1e-9
    ra = (12194**2 * f2**2) / (
        (f2 + 20.6**2) * np.sqrt((f2 + 107.7**2) * (f2 + 737.9**2)) * (f2 + 12194**2)
    )
    return np.sqrt(np.clip(ra * 10 ** (2 / 20), 0.03, 1.2)) / np.sqrt(np.maximum(f, 100.0))


def decimate(x: np.ndarray) -> np.ndarray:
    n = len(x) // DOWN
    return np.fft.irfft(np.fft.rfft(x)[: n // 2 + 1], n) * n / len(x)


def band_templates(centres, rate: float, length: int = 1 << 17, seed: int = 3) -> np.ndarray:
    """One second and more of each noise band at unit level, through the engine's filters."""
    f = np.fft.rfftfreq(length, 1 / rate)
    rng = np.random.default_rng(seed)
    out = []
    for hz in centres:
        h = model.band_response(hz, f, RATE) * model.lowpass_response(f, RATE)
        h /= np.sqrt(np.mean(np.abs(h) ** 2))
        out.append(np.fft.irfft(np.fft.rfft(rng.standard_normal(length)) * h, length))
    return np.array(out)


def refine(target: np.ndarray, partials, bands, steps: int = STEPS):
    """`(partials, bands)` of one channel of one sound, moved towards `target` (at `RATE`)."""
    import torch

    def stft(x, size):
        spec = torch.stft(
            x,
            size,
            size // 4,
            window=torch.hann_window(size),
            center=True,
            pad_mode="constant",
            return_complex=True,
        )
        return spec.abs() ** 2

    def tensor(x):
        return torch.tensor(np.asarray(x), dtype=torch.float32)

    torch.manual_seed(1)
    # One thread is several times faster here than a pool, and repeatable.
    torch.set_num_threads(1)
    rate = RATE / DOWN
    x = decimate(target)
    n = len(x)
    wanted = tensor(x)
    scale = float(np.sqrt(np.mean(x**2))) + 1e-12
    hz, t60, amp, phase = (np.array(v) for v in zip(*partials))
    cos = tensor(amp * np.cos(phase) / scale).requires_grad_()
    sin = tensor(amp * np.sin(phase) / scale).requires_grad_()
    log_t60 = tensor(np.log(t60)).requires_grad_()
    move = torch.zeros(len(hz), requires_grad=True)
    log_level = tensor(np.log(np.array([levels for _, levels in bands]) + 1e-7)).requires_grad_()
    # No partial outlives the sound by much, as in the fit.
    longest = float(np.log(min(12.0, 1.5 * model.decay_time(target, RATE))))
    shortest = float(np.log(0.02))
    t = tensor(np.arange(n) / rate)
    rise = tensor(model.rise(rate, n))
    noise = tensor(band_templates([c for c, _ in bands], rate))
    unit = {w: torch.stack([stft(v, w).mean(1) for v in noise]) for w in WINDOWS}
    power = {w: stft(wanted, w) for w in WINDOWS}
    floor = {w: power[w].max() * 3e-7 for w in WINDOWS}
    weight = {}
    for w in WINDOWS:
        band = tensor(heard(np.fft.rfftfreq(w, 1 / rate)))[:, None]
        cell = band * (power[w] + floor[w]) ** 0.2
        weight[w] = cell / cell.sum()
    # The power of each third octave too: one take's spectrum is jagged, and matching its log bin
    # by bin alone leaves noise about 2 dB short.
    thirds = {}
    for w in WINDOWS[1:]:
        f = np.fft.rfftfreq(w, 1 / rate)
        thirds[w] = tensor(
            [(f >= c * 2 ** (-1 / 6)) & (f < c * 2 ** (1 / 6)) for c in model.BAND_CENTRES]
        )
    points = np.array(model.BREAKPOINTS)

    def envelope(times):
        i = np.clip(np.searchsorted(points, times, side="right") - 1, 0, len(points) - 2)
        u = tensor(np.clip((times - points[i]) / (points[i + 1] - points[i]), 0, 1))
        return torch.exp(log_level[:, i] * (1 - u) + log_level[:, i + 1] * u)

    def tone():
        f = tensor(hz) + torch.tanh(move) * REACH_HZ
        d = torch.exp(torch.clamp(log_t60, shortest, longest))
        arg = 2 * np.pi * f[:, None] * t[None, :]
        fall = torch.exp(-6.907755 * t[None, :] / d[:, None])
        wave = cos[:, None] * torch.sin(arg) + sin[:, None] * torch.cos(arg)
        return (wave * fall).sum(0) * rise * scale, f, d

    opt = torch.optim.Adam(
        [
            {"params": [cos, sin], "lr": 0.012},
            {"params": [log_t60, move], "lr": 0.02},
            {"params": [log_level], "lr": 0.04},
        ]
    )
    schedule = torch.optim.lr_scheduler.CosineAnnealingLR(opt, steps)
    for _ in range(steps):
        y = tone()[0]
        loss = 0
        for w in WINDOWS:
            at = np.arange(power[w].shape[1]) * (w // 4) / rate
            made = stft(y, w) + (envelope(at) ** 2).T.matmul(unit[w]).T
            apart = 0.5 * torch.abs(torch.log(made + floor[w]) - torch.log(power[w] + floor[w]))
            magnitude = torch.sqrt(power[w] + 1e-12)
            loss = loss + (apart * weight[w]).sum()
            if w in thirds:
                pooled, goal = thirds[w] @ made, thirds[w] @ power[w]
                share = (goal + floor[w]) ** 0.25
                off = torch.abs(torch.log(pooled + floor[w]) - torch.log(goal + floor[w]))
                loss = loss + 0.5 * (off * share).sum() / share.sum()
            loss = loss + 0.5 * torch.linalg.norm(
                torch.sqrt(made + 1e-12) - magnitude
            ) / torch.linalg.norm(magnitude)
        opt.zero_grad()
        loss.backward()
        opt.step()
        schedule.step()
    with torch.no_grad():
        _, f, d = tone()
        c, s = cos.numpy() * scale, sin.numpy() * scale
        tones = sorted(
            (float(a), float(b), float(np.hypot(p, q)), float(np.arctan2(q, p)))
            for a, b, p, q in zip(f.numpy(), d.numpy(), c, s)
        )
        levels = np.exp(log_level.numpy())
    seen = int((points < n / rate).sum())
    levels = np.where(levels[:, :seen] < SILENT, 1e-7, levels[:, :seen])
    fitted = [
        (centre, tuple(float(min(v, 0.99)) for v in model._extend(row)))
        for (centre, _), row in zip(bands, levels)
    ]
    return tones, fitted


def main(argv=None) -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("demo")
    ap.add_argument("direct")
    ap.add_argument("--table", required=True, help="video_table.rs, read and rewritten")
    ap.add_argument("--steps", type=int, default=STEPS)
    args = ap.parse_args(argv)
    rate, demo, direct = fit.load(args.demo, args.direct)
    if rate != RATE:
        raise SystemExit(f"the recordings must be at {RATE} Hz")
    every = fit.targets(demo, direct, rate)
    with open(args.table, encoding="utf-8") as f:
        table = read_table(f.read())
    for event in fit.EVENTS:
        made = {}
        for channel, target in every[event].items():
            partials, bands = refine(target, *table[event, channel], steps=args.steps)
            table[event, channel] = (partials, bands)
            n = len(target)
            made[channel] = model.synth_partials(partials, rate, n) + model.synth_noise(
                bands, rate, n, seed=2
            )
        if event in fit.HELD:
            held = fit.real_play(demo, direct, rate, fit.HELD[event], event == "hard")
            print(line(f"{event}: refined on the held play", score(held, fit.stereo(made), rate)))
    with open(args.table, "w", encoding="utf-8") as f:
        f.write(fit.rust_table(table))


if __name__ == "__main__":
    main()
