#!/usr/bin/env python3
"""Level-blind measures between a demo recording and a render of its transcribed notes.

Absolute level and key velocity are not compared: every spectrum is gain-removed and every
envelope figure is relative to its own note. All limits are `ASSUMED`.

`trust_mask` keeps the windows where the pitch content of a render agrees with the recording;
the transcription is only believed there, and the same mask is used for every renderer.
Signals are `(frames, 2)` float arrays at one rate. Spectra and envelopes average the power of
the two channels, never the mix `(L + R) / 2`: a wide recording keeps most of its energy in the side
signal, which the mix throws away.
"""

from __future__ import annotations

import numpy as np

FFT = 8192
HOP = 2048
MIDI_LO, MIDI_HI = 24, 120
#: ASSUMED: mean cosine of the semitone spectra above which a window's notes are believed.
TRUST_MIN = 0.80
WINDOW_S = 1.0
#: ASSUMED: third-octave bands this far under the recording's strongest one are not scored
#: (they are MP3 noise floor or nothing); the top edge stays under the usual MP3 cut.
BAND_FLOOR_DB = 45.0
BAND_TOP_HZ = 14000.0
GROUPS = {
    "low": (30.0, 250.0),
    "lowmid": (250.0, 1000.0),
    "himid": (1000.0, 4000.0),
    "high": (4000.0, BAND_TOP_HZ),
}


def power_frames(x: np.ndarray, n: int = FFT, hop: int = HOP) -> np.ndarray:
    """Hann-windowed power spectra, `(frames, n // 2 + 1)`; the channels' powers are averaged."""
    if x.ndim == 2:
        return np.mean([power_frames(x[:, c], n, hop) for c in range(x.shape[1])], axis=0)
    y = x
    if len(y) < n:
        y = np.pad(y, (0, n - len(y)))
    count = 1 + (len(y) - n) // hop
    win = np.hanning(n)
    return np.array(
        [np.abs(np.fft.rfft(y[i * hop : i * hop + n] * win)) ** 2 for i in range(count)]
    )


def semitone_frames(x: np.ndarray, rate: int) -> np.ndarray:
    """Log-compressed energy per MIDI note, `(frames, MIDI_HI - MIDI_LO)`."""
    p = power_frames(x)
    freq = np.fft.rfftfreq(FFT, 1.0 / rate)
    note = np.full(len(freq), -1)
    ok = freq > 0
    note[ok] = np.round(69 + 12 * np.log2(freq[ok] / 440.0)).astype(int) - MIDI_LO
    out = np.zeros((len(p), MIDI_HI - MIDI_LO))
    for k in range(MIDI_HI - MIDI_LO):
        bins = note == k
        if bins.any():
            out[:, k] = p[:, bins].sum(axis=1)
    floor = max(float(out.max()), 1e-20) * 1e-4
    return np.log10(1.0 + out / floor)


def similarity(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    """Cosine of each pair of frames of two semitone spectrograms (0 where either is silent)."""
    n = min(len(a), len(b))
    a, b = a[:n], b[:n]
    norm = np.linalg.norm(a, axis=1) * np.linalg.norm(b, axis=1)
    return np.divide((a * b).sum(axis=1), norm, out=np.zeros(n), where=norm > 1e-9)


def trust_mask(hw: np.ndarray, renders: list[np.ndarray], rate: int) -> tuple[np.ndarray, float]:
    """Per STFT frame: inside a window where some render plays the recording's pitches.

    Returns `(mask, trusted fraction of the sounding windows)`.
    """
    ref = semitone_frames(hw, rate)
    sims = np.max(
        np.array([np.resize(similarity(ref, semitone_frames(r, rate)), len(ref)) for r in renders]),
        axis=0,
    )
    energy = power_frames(hw).sum(axis=1)
    sounding = energy > energy.max() * 1e-4
    step = max(1, int(round(WINDOW_S * rate / HOP)))
    mask = np.zeros(len(ref), dtype=bool)
    windows = trusted = 0
    for i in range(0, len(ref), step):
        part = sounding[i : i + step]
        if part.sum() < max(1, len(part) // 4):
            continue
        windows += 1
        if sims[i : i + step][part].mean() >= TRUST_MIN:
            trusted += 1
            mask[i : i + step] = part
    return mask, trusted / windows if windows else 0.0


def third_octave(x: np.ndarray, rate: int, mask: np.ndarray | None = None) -> tuple:
    """`(centre Hz, mean band power)` of the masked frames."""
    p = power_frames(x)
    if mask is not None:
        p = p[: len(mask)][mask[: len(p)]]
    spec = p.mean(axis=0) if len(p) else np.zeros(FFT // 2 + 1)
    freq = np.fft.rfftfreq(FFT, 1.0 / rate)
    centres = 31.5 * 2.0 ** (np.arange(0, 27) / 3.0)
    centres = centres[centres <= BAND_TOP_HZ]
    edge = 2.0 ** (1.0 / 6.0)
    bands = np.array([spec[(freq >= c / edge) & (freq < c * edge)].sum() for c in centres])
    return centres, bands


def colour(hw: np.ndarray, sim: np.ndarray, rate: int, mask: np.ndarray | None = None) -> dict:
    """Gain-removed third-octave gaps, render minus recording, in dB."""
    centres, a = third_octave(hw, rate, mask)
    _, b = third_octave(sim, rate, mask)
    da, db = 10 * np.log10(a + 1e-20), 10 * np.log10(b + 1e-20)
    used = da > da.max() - BAND_FLOOR_DB
    if not used.any() or a.sum() <= 0 or b.sum() <= 0:  # nothing to compare with silence
        return {"colour": float("nan")} | {name: float("nan") for name in GROUPS}
    weight = a[used] / a[used].sum()
    offset = float(10 * np.log10(np.sum(weight * 10 ** ((db[used] - da[used]) / 10)) + 1e-20))
    gap = db - da - offset
    out = {"colour": float(np.mean(np.abs(gap[used] - np.median(gap[used]))))}
    median = float(np.median(gap[used]))
    for name, (lo, hi) in GROUPS.items():
        sel = used & (centres >= lo) & (centres < hi)
        out[name] = float(np.mean(gap[sel]) - median) if sel.any() else float("nan")
    return out


def centroid(x: np.ndarray, rate: int, mask: np.ndarray | None = None) -> float:
    """Median power centroid (Hz, 30 Hz..BAND_TOP_HZ) of the masked frames."""
    p = power_frames(x)
    if mask is not None:
        p = p[: len(mask)][mask[: len(p)]]
    freq = np.fft.rfftfreq(FFT, 1.0 / rate)
    sel = (freq >= 30) & (freq <= BAND_TOP_HZ)
    total = p[:, sel].sum(axis=1)
    ok = total > 1e-12
    if not ok.any():
        return float("nan")
    return float(np.median((p[:, sel][ok] * freq[sel]).sum(axis=1) / total[ok]))


def width_db(x: np.ndarray, rate: int, mask: np.ndarray | None = None) -> float:
    """Side over mid energy in dB over the masked frames (-120 for mono, NaN for silence)."""
    mid = power_frames((x[:, 0] + x[:, 1]) / 2)
    side = power_frames((x[:, 0] - x[:, 1]) / 2)
    if mask is not None:
        mid, side = mid[: len(mask)][mask[: len(mid)]], side[: len(mask)][mask[: len(side)]]
    if mid.sum() + side.sum() <= 1e-12:
        return float("nan")
    return float(np.clip(10 * np.log10((side.sum() + 1e-20) / (mid.sum() + 1e-20)), -120, 60))


def envelope_db(x: np.ndarray, rate: int, hop_s: float = 0.005) -> np.ndarray:
    """RMS level per `hop_s`, the channels' powers averaged."""
    hop = int(round(rate * hop_s))
    power = x**2 if x.ndim == 1 else (x**2).mean(axis=1)
    n = len(power) // hop
    rms = np.sqrt(power[: n * hop].reshape(n, hop).mean(axis=1))
    return 20 * np.log10(rms + 1e-9)


def note_shape(x: np.ndarray, rate: int, notes: list[dict]) -> dict:
    """Medians over the notes: attack time, decay slope and early-to-late brightness.

    `attack_ms` is the time from the onset to 90 % of the amplitude peak of the first 300 ms;
    `decay_db_s` the line fit from that peak to the note off (notes over 0.35 s); `bright` the
    centroid 20..80 ms after the onset over the centroid 250..450 ms after it, in octaves.
    """
    env = envelope_db(x, rate)
    attack, decay, bright = [], [], []
    for n in notes:
        a = int(n["onset_s"] / 0.005)
        b = min(int(n["offset_s"] / 0.005), len(env))
        head = env[a : min(a + 60, b)]
        if len(head) < 4:
            continue
        peak = head.max()
        t = int(np.argmax(head >= peak - 0.9))
        attack.append(t * 5.0)
        tail = env[a + int(np.argmax(head)) : b]
        if len(tail) >= 50:
            decay.append(float(np.polyfit(np.arange(len(tail)) * 0.005, tail, 1)[0]))
        if n["offset_s"] - n["onset_s"] >= 0.45:
            early, late = (
                _centroid_at(x, rate, n["onset_s"] + s, d) for s, d in ((0.02, 0.06), (0.25, 0.2))
            )
            if early and late:
                bright.append(float(np.log2(early / late)))

    def median(v: list[float]) -> float:
        return float(np.median(v)) if v else float("nan")

    return {"attack_ms": median(attack), "decay_db_s": median(decay), "bright": median(bright)}


def _centroid_at(x: np.ndarray, rate: int, start: float, length: float) -> float | None:
    seg = x[int(start * rate) : int((start + length) * rate)]
    if len(seg) < 256:
        return None
    seg = seg.reshape(len(seg), -1)
    window = np.hanning(len(seg))[:, None]
    p = (np.abs(np.fft.rfft(seg * window, axis=0)) ** 2).mean(axis=1)
    freq = np.fft.rfftfreq(len(seg), 1.0 / rate)
    sel = (freq >= 30) & (freq <= BAND_TOP_HZ)
    total = p[sel].sum()
    return float((p[sel] * freq[sel]).sum() / total) if total > 1e-10 else None


def modulation(x: np.ndarray, rate: int, notes: list[dict]) -> dict:
    """Amplitude modulation of the held parts of notes of 1 s or more.

    `mod_db` is the RMS of the detrended 10 ms envelope, `mod_hz` the median of its strongest
    frequency in 0.7..12 Hz.
    """
    env = envelope_db(x, rate, 0.01)
    depth, freq = [], []
    for n in notes:
        a = int((n["onset_s"] + 0.15) / 0.01)
        b = min(int(n["offset_s"] / 0.01), len(env))
        if b - a < 85:
            continue
        seg = env[a:b]
        t = np.arange(len(seg))
        seg = seg - np.polyval(np.polyfit(t, seg, 2), t)
        depth.append(float(np.sqrt(np.mean(seg**2))))
        spec = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 2048))
        f = np.fft.rfftfreq(2048, 0.01)
        sel = (f >= 0.7) & (f <= 12)
        freq.append(float(f[sel][np.argmax(spec[sel])]))
    if not depth:
        return {"mod_db": float("nan"), "mod_hz": float("nan")}
    return {"mod_db": float(np.median(depth)), "mod_hz": float(np.median(freq))}


def end_decay(x: np.ndarray, rate: int, hop_s: float = 0.02, look_s: float = 6.0) -> float:
    """Slope (dB/s) of the final release: the reverb or release tail that ends a performance.

    The line is fitted from the last moment within 6 dB of the loudest of the final `look_s`
    seconds down to 36 dB under it (or the end). NaN when that stretch is under 0.3 s. It says
    nothing about a passage cut in the middle of a performance.
    """
    env = envelope_db(x, rate, hop_s)[-int(look_s / hop_s) :]
    if len(env) < 4 or env.max() < -80:
        return float("nan")
    peak = env.max()
    start = int(np.flatnonzero(env > peak - 6)[-1])
    below = np.flatnonzero(env[start:] < peak - 36)
    seg = env[start : start + int(below[0])] if below.size else env[start:]
    if len(seg) * hop_s < 0.3:
        return float("nan")
    return float(np.polyfit(np.arange(len(seg)) * hop_s, seg, 1)[0])


def onset_lag(hw: np.ndarray, sim: np.ndarray, rate: int, max_s: float = 0.15) -> int:
    """Samples `sim` must be delayed (negative: advanced) to line its attacks up with `hw`."""
    hop = int(rate * 0.002)

    def rise(x: np.ndarray) -> np.ndarray:
        env = envelope_db(x, rate, 0.002)
        env = np.maximum(env, env.max() - 50)
        return np.maximum(np.diff(env, prepend=env[:1]), 0)

    a, b = rise(hw), rise(sim)
    n = max(len(a), len(b))
    a, b = np.pad(a, (0, n - len(a))), np.pad(b, (0, n - len(b)))
    reach = int(max_s * rate / hop)
    scores = [float(np.dot(a, np.roll(b, k))) for k in range(-reach, reach + 1)]
    return (int(np.argmax(scores)) - reach) * hop


def delay(x: np.ndarray, samples: int, length: int) -> np.ndarray:
    """`x` delayed by `samples` (negative: advanced), cut or padded to `length` frames."""
    out = np.zeros((length, x.shape[1]))
    src = x[max(0, -samples) :]
    start = max(0, samples)
    n = min(len(src), length - start)
    if n > 0:
        out[start : start + n] = src[:n]
    return out


def measure(
    hw: np.ndarray, sim: np.ndarray, rate: int, notes: list[dict], mask: np.ndarray
) -> dict:
    """Every figure of `sim` against `hw`: gaps are render minus reference."""
    out = {f"d_{k}": v for k, v in colour(hw, sim, rate, mask).items()}
    out["cent_ref"], out["cent_sim"] = centroid(hw, rate, mask), centroid(sim, rate, mask)
    out["width_ref"], out["width_sim"] = width_db(hw, rate, mask), width_db(sim, rate, mask)
    held = [n for n in notes if _trusted(n, mask, rate)]
    for name, x in (("ref", hw), ("sim", sim)):
        shape = note_shape(x, rate, held) | modulation(x, rate, held)
        out |= {f"{k}_{name}": v for k, v in shape.items()}
    return out


def _trusted(note: dict, mask: np.ndarray, rate: int) -> bool:
    i = int(note["onset_s"] * rate / HOP)
    return 0 <= i < len(mask) and bool(mask[i])
