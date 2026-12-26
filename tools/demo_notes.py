#!/usr/bin/env python3
"""Note lists for demo recordings: a monophonic YIN tracker and helpers on note events.

The events are the format of `ns4 render-patch --events` (`midi`, `onset_s`, `offset_s`,
`velocity`, plus a `pedal` list). Piano demos come from a transcriber through
`tools/midi_events.py`; synth leads and basses, where that transcriber is weak, come from
`track`. Every threshold here is `ASSUMED` (textbook YIN settings, chosen by eye on
spectrograms); a note list is only used on the windows `demo_metrics.trust_mask` accepts.

    python tools/demo_notes.py track IN.wav OUT.json [--fmin 30] [--fmax 2000]
    python tools/demo_notes.py chords IN.wav OUT.json --segments 0.2:3.7,3.7:7.0
    python tools/demo_notes.py trace OUT.csv name=A.wav name=B.wav --lo 34 --hi 49

Note lists of vendor demos are derived from vendor audio: keep them under `.reference/`.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

import numpy as np

HOP_S = 0.005
YIN_WINDOW = 2048
#: ASSUMED: aperiodicity above this is unvoiced (YIN's "absolute threshold" range is 0.1..0.2;
#: detuned unison saws need more room).
VOICED_MAX = 0.35
#: ASSUMED: frames this far under the loudest one are silence.
FLOOR_DB = -40.0
#: ASSUMED: a rise of this much within 20 ms is a new attack on the same pitch.
RETRIGGER_DB = 7.0
MIN_NOTE_S = 0.04


def midi_of(f0: np.ndarray) -> np.ndarray:
    """MIDI note number (float) of frequencies in Hz; 0 Hz gives 0."""
    out = np.zeros_like(f0, dtype=float)
    ok = f0 > 0
    out[ok] = 69.0 + 12.0 * np.log2(f0[ok] / 440.0)
    return out


def yin(
    x: np.ndarray, rate: int, fmin: float = 30.0, fmax: float = 2000.0
) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """YIN per `HOP_S` frame: `(f0 Hz, aperiodicity 0..1, rms)`."""
    hop = int(round(rate * HOP_S))
    lag_max = int(rate / fmin) + 1
    lag_min = max(2, int(rate / fmax))
    w = YIN_WINDOW
    span = w + lag_max
    padded = np.concatenate([np.zeros(span // 2), x.astype(float), np.zeros(span)])
    n = len(x) // hop
    f0, ap, rms = np.zeros(n), np.ones(n), np.zeros(n)
    size = 1 << int(np.ceil(np.log2(span + w)))
    for i in range(n):
        seg = padded[i * hop : i * hop + span]
        head = seg[:w]
        mid = i * hop + span // 2
        rms[i] = np.sqrt(np.mean(padded[mid - hop : mid + hop] ** 2))
        cross = np.fft.irfft(np.conj(np.fft.rfft(head, size)) * np.fft.rfft(seg, size), size)
        energy = np.concatenate([[0.0], np.cumsum(seg**2)])
        lagged = energy[w : w + lag_max] - energy[:lag_max]
        diff = np.maximum(lagged[0] + lagged - 2.0 * cross[:lag_max], 0.0)
        cmnd = np.ones(lag_max)
        cmnd[1:] = diff[1:] * np.arange(1, lag_max) / np.maximum(np.cumsum(diff[1:]), 1e-12)
        band = cmnd[lag_min:]
        if not band.size or lagged[0] <= 1e-12:
            continue
        low = np.flatnonzero(band < 0.15)
        k = int(low[0]) if low.size else int(np.argmin(band))
        while k + 1 < band.size and band[k + 1] < band[k]:
            k += 1
        lag = k + lag_min
        if 0 < lag < lag_max - 1:
            a, b, c = cmnd[lag - 1], cmnd[lag], cmnd[lag + 1]
            denom = a - 2 * b + c
            shift = 0.5 * (a - c) / denom if abs(denom) > 1e-12 else 0.0
        else:
            shift = 0.0
        f0[i] = rate / (lag + shift)
        ap[i] = min(1.0, float(cmnd[lag]))
    return f0, ap, rms


def segment(f0: np.ndarray, ap: np.ndarray, rms: np.ndarray, velocity: int = 90) -> list[dict]:
    """Cuts a YIN track into notes at pitch changes, silences and re-attacks."""
    if not len(f0):
        return []
    loud = 20 * np.log10(np.maximum(rms, 1e-9))
    voiced = (ap < VOICED_MAX) & (loud > loud.max() + FLOOR_DB) & (f0 > 0)
    note = midi_of(f0)
    min_len = int(round(MIN_NOTE_S / HOP_S))
    back = int(round(0.02 / HOP_S))
    notes: list[dict] = []
    start, pitches, last_attack = None, [], 0

    def close(end: int) -> None:
        if start is not None and end - start >= min_len:
            notes.append(
                {
                    "midi": int(round(float(np.median(pitches)))),
                    "onset_s": round(start * HOP_S, 4),
                    "offset_s": round(end * HOP_S, 4),
                    "velocity": velocity,
                }
            )

    change = 0
    for i in range(len(f0)):
        if not voiced[i]:
            close(i)
            start, pitches, change = None, [], 0
            continue
        if start is None:
            start, pitches, last_attack = i, [note[i]], i
            continue
        if i - last_attack > min_len and loud[i] - loud[max(0, i - back)] > RETRIGGER_DB:
            close(i)
            start, pitches, last_attack, change = i, [note[i]], i, 0
            continue
        if abs(note[i] - np.median(pitches[-40:])) > 0.6:
            change += 1
            if change >= min_len // 2:
                first = i - change + 1
                close(first)
                start, pitches, change = first, list(note[first : i + 1]), 0
        else:
            change = 0
            pitches.append(note[i])
    close(len(f0))
    return notes


def peaks(x: np.ndarray, rate: int, floor_db: float = -14.0) -> list[tuple[float, float]]:
    """Spectral peaks of a steady segment as `(MIDI pitch, dB under the strongest)`, low first."""
    size = 1 << 18
    spec = np.abs(np.fft.rfft(x * np.hanning(len(x)), size))
    spec[: int(30 * size / rate)] = 0.0
    top = spec.max()
    if top <= 0:
        return []
    out = []
    wide = max(3, int(4 * size / rate))
    for i in np.flatnonzero(spec > top * 10 ** (floor_db / 20)):
        if i + 1 >= len(spec) or spec[i] < spec[max(0, i - wide) : i + wide + 1].max():
            continue
        a, b, c = np.log(spec[i - 1 : i + 2] + 1e-12)
        d = 0.5 * (a - c) / (a - 2 * b + c) if abs(a - 2 * b + c) > 1e-12 else 0.0
        freq = (i + d) * rate / size
        out.append((float(midi_of(np.array([freq]))[0]), float(20 * np.log10(spec[i] / top))))
    return out


#: ASSUMED: a partial this much louder than a saw harmonic of a lower note (amplitude 1 / k) is a
#: note of its own.
EXTRA_DB = 9.0


def chord_keys(found: list[tuple[float, float]]) -> list[int]:
    """Fundamentals of a chord from its peaks, taking each tone for a saw-like harmonic series."""
    notes: list[tuple[float, float]] = []
    for pitch, level in found:
        if abs(pitch - round(pitch)) > 0.15:
            continue  # vibrato sidebands and leakage
        explained = False
        for low, low_db in notes:
            k = 2 ** ((pitch - low) / 12)
            if abs(12 * np.log2(k / max(1, round(k)))) < 0.3 and round(k) >= 1:
                explained |= level <= low_db - 20 * np.log10(round(k)) + EXTRA_DB
        if not explained:
            notes.append((pitch, level))
    return sorted({int(round(p)) for p, _ in notes})


def chords(
    x: np.ndarray, rate: int, segments: list[tuple[float, float]], velocity: int = 90
) -> list[dict]:
    """Block chords read from hand-marked segments; a key carried into the next one is held."""
    held: dict[int, dict] = {}
    out: list[dict] = []
    for start, end in segments:
        part = x[int((start + 0.4 * (end - start)) * rate) : int(end * rate)]
        keys = chord_keys(peaks(part, rate)) if len(part) > 512 else []
        for key, note in list(held.items()):
            if key not in keys or start - note["offset_s"] > 0.08:
                out.append(held.pop(key))
        for key in keys:
            if key in held:
                held[key]["offset_s"] = end
            else:
                held[key] = {"midi": key, "onset_s": start, "offset_s": end, "velocity": velocity}
    out.extend(held.values())
    return sorted(out, key=lambda n: (n["onset_s"], n["midi"]))


def transpose(notes: list[dict], semitones: int) -> list[dict]:
    """A copy with every key moved by `semitones`; keys outside 0..127 are dropped."""
    return [
        {**n, "midi": n["midi"] + semitones} for n in notes if 0 <= n["midi"] + semitones <= 127
    ]


def legato(notes: list[dict], overlap_s: float = 0.01, gap_s: float = 0.03) -> list[dict]:
    """Holds a note into the next one when the gap between them is under `gap_s`."""
    out = [dict(n) for n in sorted(notes, key=lambda n: n["onset_s"])]
    for a, b in zip(out, out[1:]):
        if 0 <= b["onset_s"] - a["offset_s"] < gap_s and a["midi"] != b["midi"]:
            a["offset_s"] = round(b["onset_s"] + overlap_s, 4)
    return out


def window(doc: dict, t0: float, t1: float) -> dict:
    """The events of `[t0, t1)` moved to start at 0; held notes and pedal are clipped."""
    events = []
    for n in doc.get("events", []):
        on, off = max(n["onset_s"], t0), min(n["offset_s"], t1)
        if n["onset_s"] < t1 and off - on >= 0.02:
            events.append({**n, "onset_s": round(on - t0, 4), "offset_s": round(off - t0, 4)})
    pedal, held = [], None
    for p in doc.get("pedal", []):
        if p["t"] < t0:
            held = p["value"]
        elif p["t"] < t1:
            pedal.append({"t": round(p["t"] - t0, 4), "value": p["value"]})
    if held is not None:
        pedal.insert(0, {"t": 0.0, "value": held})
    return {"events": events, "pedal": pedal}


def fold_pedal(doc: dict) -> dict:
    """The same notes without a sustain pedal: each held note lasts until the pedal comes up.

    A note never runs into the next strike of its own key. For a renderer that cannot take CC64.
    """
    spans, down = [], None
    for p in sorted(doc.get("pedal", []), key=lambda p: p["t"]):
        if p["value"] >= 64 and down is None:
            down = p["t"]
        elif p["value"] < 64 and down is not None:
            spans.append((down, p["t"]))
            down = None
    end = max((n["offset_s"] for n in doc["events"]), default=0.0)
    if down is not None:
        spans.append((down, max(end, down)))
    out = []
    for n in doc["events"]:
        off = next((up for dn_, up in spans if dn_ <= n["offset_s"] < up), n["offset_s"])
        later = [m["onset_s"] for m in doc["events"] if m["midi"] == n["midi"]]
        later = [t for t in later if t > n["onset_s"]]
        out.append({**n, "offset_s": min([off, *later])})
    return {"events": out, "pedal": []}


def spread(script: list[str], step: int) -> list[str]:
    """Events that share a tick, `step` ticks apart: the LLE piano route faults on two at once."""
    seen: dict[str, int] = {}
    out = []
    for event in script:
        tick, rest = event.split(":", 1)
        n = seen.get(tick, 0)
        seen[tick] = n + 1
        out.append(f"{int(tick) + n * step}:{rest}")
    return out


def tick_script(doc: dict, lead_ticks: int, tick_rate: int = 24000) -> list[str]:
    """`tick:on|off|cc:...` events (the grammar of `lle_census_native --event`), in time order.

    At one tick a note off sorts before a note on, so a repeated key is struck again.
    """
    rows: list[tuple[int, int, str]] = []
    for n in doc.get("events", []):
        on = lead_ticks + int(round(n["onset_s"] * tick_rate))
        off = lead_ticks + int(round(n["offset_s"] * tick_rate))
        rows.append((on, 2, f"{on}:on:{n['midi']}:{n.get('velocity', 90)}"))
        rows.append((off, 0, f"{off}:off:{n['midi']}"))
    for p in doc.get("pedal", []):
        at = lead_ticks + int(round(p["t"] * tick_rate))
        rows.append((at, 1, f"{at}:cc:64:{int(p['value'])}"))
    return [r[2] for r in sorted(rows)]


#: ASSUMED: onset where the level first passes this share of the loudest of the first 3 s.
ONSET_SHARE = 0.1


def onset_time(x: np.ndarray, rate: int) -> float:
    """Seconds to the first 10 ms frame over `ONSET_SHARE` of the loudest one of the first 3 s."""
    hop = rate // 100
    power = (x.reshape(len(x), -1) ** 2).mean(axis=1)[: 3 * rate]
    n = len(power) // hop
    rms = np.sqrt(power[: n * hop].reshape(n, hop).mean(axis=1))
    return float(np.argmax(rms > ONSET_SHARE * rms.max()) * hop / rate)


def pitch_trace(
    x: np.ndarray, rate: int, times: list[float], lo: float, hi: float, window_s: float = 0.1
) -> list[float]:
    """MIDI pitch of the strongest partial in `lo`..`hi` at each time after the onset.

    The channels' power spectra are averaged. NaN past the end of the signal.
    """
    x = x.reshape(len(x), -1)
    start = onset_time(x, rate)
    size = 1 << 18
    freq = np.fft.rfftfreq(size, 1.0 / rate)
    band = (freq >= 440 * 2 ** ((lo - 69) / 12)) & (freq <= 440 * 2 ** ((hi - 69) / 12))
    out = []
    for t in times:
        a = max(0, int((start + t - window_s / 2) * rate))
        seg = x[a : a + int(window_s * rate)]
        if len(seg) < int(window_s * rate):
            out.append(float("nan"))
            continue
        spec = np.fft.rfft(seg * np.hanning(len(seg))[:, None], size, axis=0)
        power = (np.abs(spec) ** 2).mean(axis=1) * band
        out.append(float(midi_of(freq[int(np.argmax(power))])))
    return out


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    tr = sub.add_parser("track", help="monophonic note list of a WAV")
    tr.add_argument("wav", type=Path)
    tr.add_argument("out", type=Path)
    tr.add_argument("--fmin", type=float, default=30.0)
    tr.add_argument("--fmax", type=float, default=2000.0)
    ch = sub.add_parser("chords", help="block chords of hand-marked segments")
    ch.add_argument("wav", type=Path)
    ch.add_argument("out", type=Path)
    ch.add_argument("--segments", required=True, help="start:end,start:end,... in seconds")
    tc = sub.add_parser("trace", help="pitch over time of one partial in several WAVs, as CSV")
    tc.add_argument("out", type=Path)
    tc.add_argument("sources", nargs="+", help="name=WAV")
    tc.add_argument("--times", default="0.15,0.25,0.4,0.6,0.9,1.2,1.8,2.5")
    tc.add_argument("--lo", type=float, required=True, help="lowest MIDI pitch looked at")
    tc.add_argument("--hi", type=float, required=True, help="highest MIDI pitch looked at")
    ns = ap.parse_args(argv)
    from wav_stats import read_wav  # takes WAVE_FORMAT_EXTENSIBLE, which ffmpeg writes

    if ns.cmd == "trace":
        times = [float(t) for t in ns.times.split(",")]
        lines = ["source,time_s,midi"]
        for name, _, path in (s.partition("=") for s in ns.sources):
            x, rate = read_wav(Path(path).read_bytes())
            trace = pitch_trace(x, rate, times, ns.lo, ns.hi)
            lines += [f"{name},{t},{m:.2f}" for t, m in zip(times, trace, strict=True)]
        ns.out.write_text("\n".join(lines) + "\n")
        print(f"{ns.out}: {len(lines) - 1} rows")
        return 0
    x, rate = read_wav(ns.wav.read_bytes())
    if ns.cmd == "chords":
        marks = [tuple(map(float, s.split(":"))) for s in ns.segments.split(",")]
        notes = chords(x.mean(axis=1), rate, marks)
    else:
        notes = segment(*yin(x.mean(axis=1), rate, ns.fmin, ns.fmax))
    ns.out.write_text(json.dumps({"source": ns.cmd, "events": notes, "pedal": []}))
    print(f"{ns.out}: {len(notes)} notes")
    return 0


if __name__ == "__main__":
    sys.exit(main())
