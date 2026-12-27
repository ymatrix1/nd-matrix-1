"""The parametric pedal sound of the video voicing and how it is derived (D1763).

A sound is a set of decaying partials, each `(Hz, time to -60 dB, amplitude, phase)`, plus third
octaves of noise with a level at a few instants. A few hundred numbers: no waveform is kept.
"""

from __future__ import annotations

import numpy as np

# Instants at which each noise band has a level, seconds.
BREAKPOINTS = (0.0, 0.02, 0.06, 0.15, 0.4, 1.0, 3.0)
BAND_CENTRES = tuple(round(1000 * 2 ** (k / 3), 1) for k in range(-13, 13))
# `(low Hz, high Hz, decimation at 44.1 kHz, poles)` of each analysis band.
ANALYSIS_BANDS = (
    (30, 110, 64, 60),
    (110, 200, 48, 80),
    (200, 320, 32, 100),
    (320, 500, 24, 120),
    (500, 800, 16, 140),
    (800, 1300, 10, 140),
    (1300, 2100, 8, 120),
)
# A sound rises over this long (raised cosine), so that partials caught mid swing do not click.
RISE_S = 0.003
# Share of the partials kept for those above `HIGH_HZ`, where the strings ring: chosen by energy
# alone they would nearly all go to the low rumble.
HIGH_HZ = 300.0
HIGH_SHARE = 0.4
# The fastest the noise may be left falling after its last measured level, dB per second.
TAIL_DB_PER_S = -30.0


def band_pass(x: np.ndarray, rate: int, low: float, high: float) -> np.ndarray:
    n = len(x) * 2
    f = np.fft.rfftfreq(n, 1 / rate)
    gain = np.clip((f - low * 0.9) / (low * 0.1), 0, 1) * np.clip(
        (high * 1.1 - f) / (high * 0.1), 0, 1
    )
    return np.fft.irfft(np.fft.rfft(x, n) * gain)[: len(x)]


def poles(y: np.ndarray, order: int) -> np.ndarray:
    """Upper half plane poles of the damped sinusoids in `y` (matrix pencil)."""
    order = min(order, len(y) // 3 - 2)
    hankel = np.lib.stride_tricks.sliding_window_view(y, len(y) // 3 + 1)
    _, _, vt = np.linalg.svd(hankel, full_matrices=False)
    v = vt[:order].T
    z = np.linalg.eigvals(np.linalg.lstsq(v[:-1], v[1:], rcond=None)[0])
    z = z[(np.abs(z) > 0.9) & (z.imag > 0)]
    return z / np.maximum(np.abs(z) / 0.99999, 1.0)


def decay_time(x: np.ndarray, rate: int) -> float:
    """Seconds the whole sound takes to fall 60 dB, from the slope of its 50 ms levels after the
    loudest one."""
    w = int(0.05 * rate)
    level = 10 * np.log10(
        np.array([np.mean(x[i : i + w] ** 2) for i in range(0, len(x) - w + 1, w)]) + 1e-20
    )
    peak = int(np.argmax(level)) if len(level) else 0
    if len(level) - peak < 3:
        return 6.0
    slope = np.polyfit(np.arange(peak, len(level)) * w / rate, level[peak:], 1)[0]
    return float(np.clip(-60.0 / min(slope, -1.0), 0.3, 6.0))


def candidates(x: np.ndarray, rate: int) -> list[tuple[float, float]]:
    """`(Hz, t60_s)` of the partials found in each analysis band."""
    out = []
    for low, high, step, order in ANALYSIS_BANDS:
        step = max(1, round(step * rate / 44100))
        y = band_pass(x, rate, low, high)[::step]
        if len(y) < 60:
            continue
        for z in poles(y, order):
            hz = float(np.angle(z) * rate / step / (2 * np.pi))
            if low <= hz < high:
                out.append((hz, min(float(-6.907755 / (np.log(np.abs(z)) * rate / step)), 12.0)))
    return out


def rise(rate: int, n: int) -> np.ndarray:
    x = np.minimum(np.arange(n) / (RISE_S * rate), 1.0)
    return 0.5 - 0.5 * np.cos(np.pi * x)


def basis(found, rate: int, n: int) -> np.ndarray:
    """A decaying cosine and sine per partial, as columns."""
    t = np.arange(n) / rate
    out = np.empty((n, 2 * len(found)), np.float32)
    for i, (hz, t60) in enumerate(found):
        envelope = 10 ** (-3 * t / t60)
        out[:, 2 * i] = envelope * np.cos(2 * np.pi * hz * t)
        out[:, 2 * i + 1] = envelope * np.sin(2 * np.pi * hz * t)
    return out * rise(rate, n)[:, None].astype(np.float32)


def solve(columns: np.ndarray, x: np.ndarray, ridge: float = 1e-5) -> np.ndarray:
    """Least squares weights, on every fourth sample."""
    a = columns[::4].astype(float)
    gram = a.T @ a
    gram[np.diag_indices_from(gram)] += ridge * np.trace(gram) / len(gram) + 1e-12
    return np.linalg.solve(gram, a.T @ x[::4])


def strongest(found, energy, count: int, size: int) -> list[int]:
    """The `size` partials to keep on the way to `count`: the strongest, but never fewer above
    `HIGH_HZ` than their share of `count`."""
    order = np.argsort(energy)[::-1]
    high = [int(i) for i in order if found[i][0] > HIGH_HZ][: int(count * HIGH_SHARE)]
    rest = [int(i) for i in order if int(i) not in set(high)]
    return sorted(high + rest[: size - len(high)])


def fit_partials(
    x: np.ndarray, rate: int, count: int, passes: int = 3, stretch: float = 1.5, ridge: float = 1e-3
):
    """The `count` partials `(Hz, t60_s, amplitude, phase)` of `x`, the sum of which is
    `amplitude * sin(2 pi Hz t + phase)` decaying, and what they leave of `x`."""
    found: list[tuple[float, float]] = []
    rest = x
    # No partial outlives the sound by much: a short stretch cannot tell a longer decay, and
    # partials that cancel inside it would come apart after it.
    longest = stretch * decay_time(x, rate)
    # Each pass looks for partials in what the earlier ones left.
    for _ in range(passes):
        found += [(hz, min(t60, longest)) for hz, t60 in candidates(rest, rate)]
        columns = basis(found, rate, len(x))
        weights = solve(columns, x, ridge)
        rest = x - columns @ weights
    # Weak ones go in steps, the rest solved anew each time.
    while len(found) > count:
        energy = [
            np.sum((columns[::8, 2 * i : 2 * i + 2] @ weights[2 * i : 2 * i + 2]) ** 2)
            for i in range(len(found))
        ]
        keep = strongest(found, energy, count, max(count, int(len(found) * 0.7)))
        found = [found[i] for i in keep]
        columns = basis(found, rate, len(x))
        weights = solve(columns, x, ridge)
    partials = [
        (hz, t60, float(np.hypot(c, s)), float(np.arctan2(c, s)))
        for (hz, t60), c, s in zip(found, weights[::2], weights[1::2])
    ]
    return sorted(partials), x - columns @ weights


def synth_partials(partials, rate: int, n: int) -> np.ndarray:
    t = np.arange(n) / rate
    y = np.zeros(n)
    for hz, t60, amp, phase in partials:
        y += amp * 10 ** (-3 * t / t60) * np.sin(2 * np.pi * hz * t + phase)
    return y * rise(rate, n)


def third_octave(spectrum: np.ndarray, f: np.ndarray, hz: float) -> np.ndarray:
    return spectrum * ((f >= hz * 2 ** (-1 / 6)) & (f < hz * 2 ** (1 / 6)))


def fit_noise(rest: np.ndarray, rate: int) -> list[tuple[float, tuple[float, ...]]]:
    """`(centre Hz, RMS at each breakpoint)` of the noise in `rest`. Breakpoints past its end
    carry on with the fall seen before it, at least `TAIL_DB_PER_S`."""
    n = len(rest)
    f = np.fft.rfftfreq(n, 1 / rate)
    spectrum = np.fft.rfft(rest)
    seconds = n / rate
    bands = []
    for hz in BAND_CENTRES:
        y = np.fft.irfft(third_octave(spectrum, f, hz), n)
        levels: list[float] = []
        times: list[float] = []
        for i, at in enumerate(BREAKPOINTS):
            low = (BREAKPOINTS[i - 1] + at) / 2 if i else 0.0
            high = (at + BREAKPOINTS[i + 1]) / 2 if i + 1 < len(BREAKPOINTS) else at + 1.0
            a, b = int(low * rate), min(int(high * rate) + 1, n)
            if at <= seconds and b - a > 10:
                levels.append(float(np.sqrt(np.mean(y[a:b] ** 2))))
                times.append(at)
        while len(levels) < len(BREAKPOINTS):
            at = BREAKPOINTS[len(levels)]
            slope = TAIL_DB_PER_S
            if len(levels) > 1:
                seen = 20 * np.log10((levels[-1] + 1e-12) / (levels[-2] + 1e-12))
                slope = min(seen / (times[-1] - times[-2]), TAIL_DB_PER_S)
            levels.append(levels[-1] * 10 ** (slope * (at - times[-1]) / 20))
            times.append(at)
        bands.append((hz, tuple(levels)))
    return bands


def synth_noise(bands, rate: int, n: int, seed: int = 1) -> np.ndarray:
    rng = np.random.default_rng(seed)
    f = np.fft.rfftfreq(n, 1 / rate)
    t = np.arange(n) / rate
    y = np.zeros(n)
    for hz, levels in bands:
        white = np.fft.irfft(third_octave(np.fft.rfft(rng.standard_normal(n)), f, hz), n)
        white /= np.sqrt(np.mean(white**2)) + 1e-20
        level_db = np.interp(t, BREAKPOINTS, 20 * np.log10(np.array(levels) + 1e-12))
        y += white * 10 ** (level_db / 20)
    return y


def numbers(partials, bands) -> int:
    """How many numbers a sound of these takes."""
    return 4 * len(partials) + len(bands) * len(BREAKPOINTS)
