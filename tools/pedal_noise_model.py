"""The parametric pedal sound of the video voicing and how it is derived (D1763).

A sound is a set of decaying partials, each `(Hz, time to -60 dB, amplitude, phase)`, plus third
octaves of noise with a level at a few instants. About 1200 numbers a sound: no waveform is kept.
"""

from __future__ import annotations

import numpy as np

# Instants at which each noise band has a level, seconds.
BREAKPOINTS = (0.0, 0.02, 0.06, 0.15, 0.4, 1.0, 3.0)
# Up to 3.2 kHz: above it the recording holds only its own floor.
BAND_CENTRES = tuple(round(1000 * 2 ** (k / 3), 1) for k in range(-13, 6))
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


# The engine's noise filters, emulated here so that the fit matches what plays: `STAGES` equal
# band-pass biquads of `STAGE_Q` per third octave (together a third octave), then a low pass on the
# whole noise, because the recording falls off a cliff near 3 kHz that the bands alone smear.
STAGES = 4
STAGE_Q = 2.35
LOWPASS_HZ = 2800.0
LOWPASS_Q = (0.5176, 0.7071, 1.9319)


def biquad(b, a, f: np.ndarray, rate: int) -> np.ndarray:
    z = np.exp(-2j * np.pi * f / rate)
    return (b[0] + b[1] * z + b[2] * z**2) / (a[0] + a[1] * z + a[2] * z**2)


def band_response(hz: float, f: np.ndarray, rate: int) -> np.ndarray:
    """The band filter at `f`, scaled so that unit white noise leaves it with unit RMS."""
    w = 2 * np.pi * min(hz, 0.45 * rate) / rate
    alpha = np.sin(w) / (2 * STAGE_Q)
    b, a = (alpha, 0.0, -alpha), (1 + alpha, -2 * np.cos(w), 1 - alpha)
    full = np.linspace(0, rate / 2, 1 << 15)
    power = np.mean(np.abs(biquad(b, a, full, rate) ** STAGES) ** 2)
    return biquad(b, a, f, rate) ** STAGES / np.sqrt(power)


def lowpass_response(f: np.ndarray, rate: int) -> np.ndarray:
    w = 2 * np.pi * LOWPASS_HZ / rate
    out = np.ones(len(f), complex)
    for q in LOWPASS_Q:
        alpha = np.sin(w) / (2 * q)
        low = (1 - np.cos(w)) / 2
        out *= biquad((low, 2 * low, low), (1 + alpha, -2 * np.cos(w), 1 - alpha), f, rate)
    return out


def band_noise(hz: float, levels, rate: int, n: int, seed: int) -> np.ndarray:
    """One band as the engine makes it: white noise times the envelope, filtered."""
    t = np.arange(n) / rate
    envelope = 10 ** (np.interp(t, BREAKPOINTS, 20 * np.log10(np.array(levels) + 1e-12)) / 20)
    white = np.random.default_rng(seed).standard_normal(n) * envelope
    size = 2 * n
    f = np.fft.rfftfreq(size, 1 / rate)
    response = band_response(hz, f, rate) * lowpass_response(f, rate)
    return np.fft.irfft(np.fft.rfft(white, size) * response, size)[:n]


def synth_noise(bands, rate: int, n: int, seed: int = 1) -> np.ndarray:
    y = np.zeros(n)
    for i, (hz, levels) in enumerate(bands):
        y += band_noise(hz, levels, rate, n, seed * 100 + i)
    return y


def breakpoint_powers(x: np.ndarray, rate: int, size: int = 2048) -> np.ndarray:
    """Power of each third octave (bands x breakpoints) in a Hann window at each breakpoint that
    falls inside `x`."""
    f = np.fft.rfftfreq(size, 1 / rate)
    masks = np.array([(f >= hz * 2 ** (-1 / 6)) & (f < hz * 2 ** (1 / 6)) for hz in BAND_CENTRES])
    window = np.hanning(size)
    columns = []
    for at in BREAKPOINTS:
        if at * rate >= len(x) - size // 4:
            break
        start = min(max(int(at * rate) - size // 4, 0), max(len(x) - size, 0))
        part = x[start : start + size]
        part = np.pad(part, (0, size - len(part)))
        power = np.abs(np.fft.rfft(part * window)) ** 2
        columns.append(masks @ power)
    return np.array(columns).T


def fit_noise(
    target: np.ndarray, partials: np.ndarray, rate: int, rounds: int = 12
) -> list[tuple[float, tuple[float, ...]]]:
    """`(centre Hz, RMS at each breakpoint)` of the noise that, on top of `partials`, gives
    `target` its power in every third octave and instant. Corrected in rounds through the same
    filters the engine uses. Breakpoints past the end carry on falling, at least `TAIL_DB_PER_S`."""
    n = len(target)
    wanted = breakpoint_powers(target, rate)
    missing = np.maximum(wanted - breakpoint_powers(partials, rate), 0.0)
    # What lies 70 dB under the sound's strongest band is the recording's floor, not the sound.
    missing[wanted < wanted.max() * 1e-7] = 0.0
    seen = wanted.shape[1]
    rms = np.sqrt(np.mean(target**2))
    levels = np.full((len(BAND_CENTRES), seen), rms * 0.05)
    for _ in range(rounds):
        bands = [(hz, tuple(_extend(v))) for hz, v in zip(BAND_CENTRES, levels)]
        made = breakpoint_powers(synth_noise(bands, rate, n, seed=2), rate)
        levels *= np.clip(np.sqrt(missing / (made + 1e-30)), 0.2, 3.0) ** 0.8
        levels = np.minimum(levels, 2 * rms)
    return [(hz, tuple(float(x) for x in _extend(v))) for hz, v in zip(BAND_CENTRES, levels)]


def _extend(seen: np.ndarray) -> list[float]:
    levels = [float(v) for v in seen]
    while len(levels) < len(BREAKPOINTS):
        i = len(levels)
        slope = TAIL_DB_PER_S
        if i > 1:
            fall = 20 * np.log10((levels[-1] + 1e-12) / (levels[-2] + 1e-12))
            slope = min(fall / (BREAKPOINTS[i - 1] - BREAKPOINTS[i - 2]), TAIL_DB_PER_S)
        levels.append(levels[-1] * 10 ** (slope * (BREAKPOINTS[i] - BREAKPOINTS[i - 1]) / 20))
    return levels


def numbers(partials, bands) -> int:
    """How many numbers a sound of these takes."""
    return 4 * len(partials) + len(bands) * len(BREAKPOINTS)
