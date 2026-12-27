"""How far a render of a pedal sound is from a recording of it (D1763).

Both are `(frames, 2)` arrays in the same units and are compared for mid and side: third-octave
levels, 10 ms envelope (the first 100 ms apart), the mean log magnitude difference of three short
time spectra, and the power of the waveform difference against the recording.
"""

from __future__ import annotations

import numpy as np

THIRD_OCTAVES = tuple(round(1000 * 2 ** (k / 3), 1) for k in range(-13, 10))
WINDOWS = ((0.0, 0.3), (0.3, 1.0), (1.0, 2.0))
STFT_SIZES = (512, 2048, 8192)


def db(power) -> np.ndarray:
    return 10 * np.log10(np.asarray(power) + 1e-14)


def align(a: np.ndarray, b: np.ndarray, reach: int = 600) -> tuple[np.ndarray, np.ndarray]:
    """`b` shifted within `reach` samples onto `a` (by their mid), both cut to one length."""
    am, bm = a.mean(axis=1), b.mean(axis=1)
    n = min(len(am), len(bm)) - 2 * reach
    scores = []
    for d in range(-reach, reach + 1):
        part = bm[reach + d : reach + d + n]
        scores.append(np.dot(am[reach : reach + n], part) / (np.linalg.norm(part) + 1e-20))
    d = int(np.argmax(scores)) - reach
    b = b[d:] if d >= 0 else np.pad(b, ((-d, 0), (0, 0)))
    n = min(len(a), len(b))
    return a[:n], b[:n]


def band_powers(x: np.ndarray, rate: int, centres=THIRD_OCTAVES) -> np.ndarray:
    """Mean square of a segment in each third octave."""
    nfft = max(1 << 16, len(x))
    spec = np.abs(np.fft.rfft(x, nfft)) ** 2 * 2 / (nfft * max(len(x), 1))
    f = np.fft.rfftfreq(nfft, 1 / rate)
    return np.array(
        [spec[(f >= c * 2 ** (-1 / 6)) & (f < c * 2 ** (1 / 6))].sum() for c in centres]
    )


def third_octave_error(a: np.ndarray, b: np.ndarray, rate: int) -> tuple[float, float]:
    """Mean and largest difference in dB over the windows, in bands within 40 dB of the
    strongest."""
    errors: list[float] = []
    for low, high in WINDOWS:
        if low * rate >= len(a) - 0.1 * rate:
            continue
        s = slice(int(low * rate), int(high * rate))
        ta, tb = db(band_powers(a[s], rate)), db(band_powers(b[s], rate))
        errors += list(np.abs(ta - tb)[ta > ta.max() - 40])
    return float(np.mean(errors)), float(np.max(errors))


def envelope_error(a: np.ndarray, b: np.ndarray, rate: int) -> tuple[float, float]:
    """Mean difference of the 10 ms levels in dB, of the first 100 ms and of the rest."""
    w = int(0.01 * rate)
    levels = [db([np.mean(x[i : i + w] ** 2) for i in range(0, len(a) - w + 1, w)]) for x in (a, b)]
    diff = np.abs(levels[0] - levels[1])
    heard = levels[0] > levels[0].max() - 40
    first, rest = diff[:10][heard[:10]], diff[10:][heard[10:]]
    return float(first.mean()) if len(first) else 0.0, float(rest.mean()) if len(rest) else 0.0


def stft_db(x: np.ndarray, size: int) -> np.ndarray:
    hop = size // 4
    padded = np.concatenate([np.zeros(size - hop), x, np.zeros(size)])
    frames = np.lib.stride_tricks.sliding_window_view(padded, size)[::hop]
    return 20 * np.log10(np.abs(np.fft.rfft(frames * np.hanning(size), axis=1)) * 4 / size + 1e-7)


def stft_distance(a: np.ndarray, b: np.ndarray) -> float:
    """Mean log magnitude difference in dB at three window lengths, in cells within 50 dB of the
    loudest."""
    out = []
    for size in STFT_SIZES:
        x, y = stft_db(a, size), stft_db(b, size)
        out.append(np.abs(x - y)[x > x.max() - 50].mean())
    return float(np.mean(out))


def score(reference: np.ndarray, test: np.ndarray, rate: int) -> dict[str, dict[str, float]]:
    """Every distance, for mid and side."""
    reference, test = align(reference, test, int(0.013 * rate))
    out = {}
    for name, sign in (("mid", 1), ("side", -1)):
        a = (reference[:, 0] + sign * reference[:, 1]) / 2
        b = (test[:, 0] + sign * test[:, 1]) / 2
        third = third_octave_error(a, b, rate)
        envelope = envelope_error(a, b, rate)
        out[name] = {
            "third_mean": third[0],
            "third_max": third[1],
            "env_first": envelope[0],
            "env_rest": envelope[1],
            "stft": stft_distance(a, b),
            "residual": float(db(np.sum((a - b) ** 2)) - db(np.sum(a**2))),
        }
    return out


def line(label: str, scores) -> str:
    return "\n".join(
        f"{label:28s} {ch:4s} third octave {v['third_mean']:4.1f} (max {v['third_max']:4.1f}) | "
        f"envelope 0-100 ms {v['env_first']:4.1f}, rest {v['env_rest']:4.1f} | "
        f"STFT {v['stft']:4.1f} | residual {v['residual']:6.1f} dB"
        for ch, v in scores.items()
    )
