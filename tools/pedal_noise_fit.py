#!/usr/bin/env python3
"""Derive the constants of the video pedal noise voicing from recordings (D1763).

The recordings are third party and never committed; only the numbers printed here go into the
repository (D20), as `crates/nord-core/src/piano/pedal_noise/video_table.rs`.
The inputs are the audio of two Stage 4 Triple Pedal 2 videos: the `demo` with the pedal meter on
screen and the `direct` line recording of a second one. Links, sizes and SHA-256:
docs/research/recording-sources-pedal-harpsichord.md.

    ffmpeg -i audio.m4a -vn -ar 44100 -c:a pcm_s16le demo.wav
    ffmpeg -i audio.webm -vn -ar 44100 -c:a pcm_s16le direct.wav
    T=crates/nord-core/src/piano/pedal_noise/video_table.rs
    python tools/pedal_noise_fit.py fit demo.wav direct.wav --rust $T
    uv run --with torch python tools/pedal_noise_refine.py demo.wav direct.wav --table $T
    cargo fmt --all
    python tools/pedal_noise_fit.py floor demo.wav direct.wav
    python tools/pedal_noise_fit.py compare demo.wav direct.wav render.wav hard

The two videos play the same samples. The demo's loudest one is distorted there (it had gain
added) and its click is weaker, so the hard press is `direct` while its clean stretch lasts,
then the demo's long tail, equalised to `direct`. One play of each sound is held out of the
fit: `compare` scores a render on it, and `floor` says how far two real plays are from each
other.
"""

from __future__ import annotations

import argparse
import wave

import numpy as np
import pedal_noise_model as model
from pedal_noise_score import band_powers, db, line, score

# The pedal sounds: `(start, seconds)` of the stretches the fit uses. In the demo the pedal meter
# tells them apart (a jump down, a slow press, heard when the pedal arrives, and a jump up).
# `direct` has no meter: the medium press precedes a release by half a second.
DEMO = {"hard": (284.418, 2.15), "soft": (273.036, 1.45)}
DIRECT = {
    # Only stretches the narrator does not talk over (speech from 120.15 to 147 s).
    # The louder, more open of the two: averaging them dulled it.
    "hard": [(150.58, 0.65)],
    "medium": [(117.86, 0.48)],
    # A lighter fast press: quieter than "hard" and without its ring at 266 Hz.
    "firm": [(148.87, 0.75)],
    "release": [(119.57, 0.42)],
    # The far louder release that follows a slammed pedal.
    "slam": [(151.39, 1.8)],
}
# Plays no fit sees: `(recording, start, seconds)`.
HELD = {
    "hard": ("demo", 261.262, 1.38),
    "medium": ("direct", 119.05, 0.48),
    "soft": ("demo", 279.956, 0.9),
    "release": ("direct", 118.39, 0.42),
    "slam": ("direct", 149.685, 0.85),
}
# Two real plays of each sound, the cleanest pairs there are.
PAIRS = {
    "hard": (("demo", 284.418, 1.38), ("demo", 261.262, 1.38)),
    "medium": (("direct", 117.86, 0.48), ("direct", 119.05, 0.48)),
    "soft": (("demo", 273.036, 0.9), ("demo", 279.956, 0.9)),
    "release": (("direct", 119.57, 0.42), ("direct", 118.39, 0.42)),
    "slam": (("direct", 151.39, 0.85), ("direct", 149.685, 0.85)),
}
EVENTS = ("hard", "medium", "soft", "release", "slam", "firm")
# `(partials, mid and side)` of every sound.
SIZES = {"mid": 160, "side": 80}


def read_wav(path: str) -> tuple[int, np.ndarray]:
    """Float samples `(frames, channels)` of a 16-bit PCM or 32-bit float WAV."""
    with open(path, "rb") as f:
        data = f.read()
    if data[:4] != b"RIFF" or data[8:12] != b"WAVE":
        raise ValueError(f"{path}: not a WAV file")
    pos, fmt, rate, channels, bits, body = 12, 0, 0, 1, 16, b""
    while pos + 8 <= len(data):
        tag, size = data[pos : pos + 4], int.from_bytes(data[pos + 4 : pos + 8], "little")
        chunk = data[pos + 8 : pos + 8 + size]
        if tag == b"fmt ":
            fmt = int.from_bytes(chunk[0:2], "little")
            channels = int.from_bytes(chunk[2:4], "little")
            rate = int.from_bytes(chunk[4:8], "little")
            bits = int.from_bytes(chunk[14:16], "little")
        elif tag == b"data":
            body = chunk
        pos += 8 + size + (size & 1)
    if bits == 16:
        x = np.frombuffer(body, "<i2").astype(float) / 32768.0
    elif bits == 32 and fmt in (3, 0xFFFE):
        x = np.frombuffer(body, "<f4").astype(float)
    else:
        raise ValueError(f"{path}: need 16-bit PCM or 32-bit float")
    return rate, x.reshape(-1, channels)


def mid_side(x: np.ndarray) -> dict[str, np.ndarray]:
    """`mid = (L + R) / 2` and `side = (L - R) / 2`; a mono signal has a silent side."""
    left, right = x[:, 0], x[:, -1]
    return {"mid": (left + right) / 2, "side": (left - right) / 2}


def write_wav(path: str, rate: int, x: np.ndarray) -> None:
    with wave.open(path, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(rate)
        w.writeframes((np.clip(x, -1, 1) * 32767).astype("<i2").tobytes())


def onset(x: np.ndarray, share: float = 0.1) -> int:
    """First sample above `share` of the signal's peak."""
    s = np.abs(x)
    return int(np.argmax(s > s.max() * share))


def clip_at_onset(x: np.ndarray, rate: int, start: float, seconds: float) -> dict[str, np.ndarray]:
    """Mid and side of the sound that begins near `start`, cut at its onset."""
    signals = mid_side(x[int((start - 0.05) * rate) : int((start + seconds + 0.1) * rate)])
    # Looked for near the start only: what follows the sound may be louder (narration).
    # A little before the threshold, so that the sound starts from silence.
    cut = max(onset(signals["mid"][: int(0.3 * rate)]) - int(0.003 * rate), 0)
    return {k: v[cut : cut + int(seconds * rate)] for k, v in signals.items()}


def align(reference: np.ndarray, x: np.ndarray, reach: int) -> int:
    """The shift of `x` within `reach` samples that best matches `reference`."""
    n = min(len(reference), len(x)) - 2 * reach
    scores = [
        np.dot(reference[reach : reach + n], x[reach + d : reach + d + n])
        for d in range(-reach, reach + 1)
    ]
    return int(np.argmax(scores)) - reach


def average(clips: list[dict[str, np.ndarray]], rate: int) -> dict[str, np.ndarray]:
    """Several plays of one sample: lined up, brought to their median level and averaged, each
    for as long as it lasts."""
    reach = int(0.004 * rate)
    levels = [np.sqrt(np.mean(c["mid"][: len(clips[-1]["mid"])] ** 2)) for c in clips]
    level = float(np.median(levels))
    n = max(len(c["mid"]) for c in clips)
    total = {k: np.zeros(n) for k in clips[0]}
    count = np.zeros(n)
    for clip, own in zip(clips, levels):
        d = 0 if clip is clips[0] else align(clips[0]["mid"], clip["mid"], reach)
        for k, v in clip.items():
            v = np.roll(v, -d)[: len(v) - max(d, 0)] * level / own
            total[k][: len(v)] += v
        count[: len(v)] += 1
    return {k: v / np.maximum(count, 1) for k, v in total.items()}


def equalise(x: np.ndarray, rate: int, gains_db: np.ndarray) -> np.ndarray:
    """`x` with a gain per third octave, interpolated over log frequency."""
    f = np.fft.rfftfreq(len(x) * 2, 1 / rate)
    curve = np.interp(np.log(np.maximum(f, 1.0)), np.log(model.BAND_CENTRES), gains_db)
    return np.fft.irfft(np.fft.rfft(x, len(x) * 2) * 10 ** (curve / 20))[: len(x)]


def quiet_gain(demo, direct, rate: int) -> float:
    """The level of `direct` against the demo in dB, from the release: a quiet sound, so free of
    the distortion of the demo's loudest one."""
    reference = clip_at_onset(demo, rate, 286.665, 0.48)["mid"]
    plays = average([clip_at_onset(direct, rate, *e) for e in DIRECT["release"]], rate)["mid"]
    n = min(len(reference), len(plays))
    return float(db(np.mean(plays[:n] ** 2)) - db(np.mean(reference[:n] ** 2)))


def hard_tone(demo, direct, rate: int) -> dict[str, np.ndarray]:
    """Per channel, the gain per third octave that turns the demo's hard press into the one of
    `direct`."""
    reference = clip_at_onset(demo, rate, DEMO["hard"][0], DIRECT["hard"][0][1])
    plays = average([clip_at_onset(direct, rate, *e) for e in DIRECT["hard"]], rate)
    # Up to the top noise band: the demo's distortion reaches far above the scored bands.
    bands = model.BAND_CENTRES
    return {
        k: db(band_powers(plays[k], rate, bands)) - db(band_powers(reference[k], rate, bands))
        for k in plays
    }


def splice(head, tail, rate: int, fade: float = 0.1) -> dict[str, np.ndarray]:
    """`head` while it lasts, then `tail`, lined up with it, over a crossfade of `fade` seconds.
    Both channels move by the shift of the mid."""
    reach = int(0.02 * rate)
    n = len(head["mid"])
    d = align(head["mid"], tail["mid"], reach)
    share = np.clip((np.arange(n) - (n - fade * rate)) / (fade * rate), 0, 1)
    out = {}
    for k, v in tail.items():
        v = np.roll(v, -d) if d >= 0 else np.concatenate([np.zeros(-d), v[:d]])
        if d > 0:
            v[-d:] = 0.0
        out[k] = v.copy()
        out[k][:n] = head[k] * (1 - share) + v[:n] * share
    return out


def targets(demo, direct, rate: int) -> dict[str, dict[str, np.ndarray]]:
    """Mid and side of every pedal sound, in the units of `direct`."""
    gains = hard_tone(demo, direct, rate)
    hard = clip_at_onset(demo, rate, *DEMO["hard"])
    tail = {k: equalise(v, rate, gains[k]) for k, v in hard.items()}
    start = average([clip_at_onset(direct, rate, *e) for e in DIRECT["hard"]], rate)
    out = {"hard": splice(start, tail, rate)}
    for event in ("medium", "release", "slam", "firm"):
        out[event] = average([clip_at_onset(direct, rate, *e) for e in DIRECT[event]], rate)
    # The soft press is only in the demo.
    soft = clip_at_onset(demo, rate, *DEMO["soft"])
    out["soft"] = {k: v * 10 ** (quiet_gain(demo, direct, rate) / 20) for k, v in soft.items()}
    return {event: out[event] for event in EVENTS}


def stereo(signals: dict[str, np.ndarray]) -> np.ndarray:
    mid, side = signals["mid"], signals["side"]
    return np.stack([mid + side, mid - side], axis=1)


def real_play(demo, direct, rate: int, play, equalised: bool = False) -> np.ndarray:
    """One play as the recordings hold it, `demo` ones brought to the units of `direct`
    (`equalised`: as the demo's hard press is, to the tone of `direct`)."""
    source, start, seconds = play
    if source == "demo":
        clip = clip_at_onset(demo, rate, start, seconds)
        if equalised:
            gains = hard_tone(demo, direct, rate)
            return stereo({k: equalise(v, rate, gains[k]) for k, v in clip.items()})
        return stereo(clip) * 10 ** (quiet_gain(demo, direct, rate) / 20)
    return stereo(clip_at_onset(direct, rate, start, seconds))


def rust_table(events) -> str:
    """`events`: `{(event, channel): (partials, bands)}`."""
    out = [
        "//! Constants of the video voicing: `tools/pedal_noise_fit.py fit`, then refined by",
        "//! `tools/pedal_noise_refine.py` (D1763).",
        "//!",
        "//! EMPIRICAL: derived from six pedal sounds in the audio of two Stage 4 Triple Pedal 2",
        "//! videos (sources, sizes and SHA-256:",
        "//! `docs/research/recording-sources-pedal-harpsichord.md`). Derived numbers only, no",
        "//! audio. Amplitudes are in full scale units of the recording; `side` is `(L - R) / 2`.",
        "",
        "// Measured values, some of which look like constants or carry spare digits.",
        "#![allow(clippy::approx_constant, clippy::excessive_precision)]",
        "",
        "use super::Sound;",
        "",
        "/// Instants at which each noise band has its levels, seconds.",
        f"pub(super) const BREAKPOINTS: [f32; {len(model.BREAKPOINTS)}] =",
        f"    [{', '.join(f'{t:.2f}' for t in model.BREAKPOINTS)}];",
    ]
    for (event, channel), (partials, bands) in events.items():
        out += [
            "",
            "#[rustfmt::skip]",
            f"pub(super) const {event.upper()}_{channel.upper()}: Sound = Sound {{",
            "    partials: &[",
        ]
        out += [
            f"        ({hz:.3f}, {t60:.4f}, {amp:.6f}, {phase:.4f}),"
            for hz, t60, amp, phase in partials
        ]
        out += ["    ],", "    bands: &["]
        out += [
            f"        ({hz:.1f}, [{', '.join(f'{v:.7f}' for v in levels)}]),"
            for hz, levels in bands
        ]
        out += ["    ],", "};"]
    names = ", ".join(f"{e.upper()}_{c.upper()}" for e, c in events)
    out += [
        "",
        "#[cfg(test)]",
        "mod tests {",
        "    use super::*;",
        "",
        "    #[test]",
        "    fn the_tables_are_sorted_and_in_range() {",
        f"        for sound in [{names}] {{",
        "            assert!(sound.partials.windows(2).all(|w| w[0].0 <= w[1].0));",
        "            assert!(sound.bands.windows(2).all(|w| w[0].0 <= w[1].0));",
        "            for &(hz, t60, amp, phase) in sound.partials {",
        "                assert!(hz > 25.0 && hz < 2_500.0 && t60 > 0.0 && t60 <= 12.0);",
        "                assert!((0.0..4.0).contains(&amp) && phase.abs() < 3.15);",
        "            }",
        "            let levels = sound.bands.iter().flat_map(|b| b.1);",
        "            assert!(levels.into_iter().all(|v| (0.0..1.0).contains(&v)));",
        "        }",
        "    }",
        "}",
        "",
    ]
    return "\n".join(out)


def fit_sound(target: np.ndarray, rate: int, count: int):
    """`(partials, bands)` of one channel of one sound."""
    partials, rest = model.fit_partials(target, rate, count)
    return partials, model.fit_noise(target, target - rest, rate)


def load(demo: str, direct: str):
    rate, x = read_wav(demo)
    other, y = read_wav(direct)
    if other != rate:
        raise ValueError("both recordings need the same sample rate")
    return rate, x, y


def cmd_fit(args) -> None:
    rate, demo, direct = load(args.demo, args.direct)
    every = targets(demo, direct, rate)
    tables = {}
    for event in EVENTS:
        made = {}
        for channel, target in every[event].items():
            partials, bands = fit_sound(target, rate, SIZES[channel])
            tables[(event, channel)] = (partials, bands)
            n = len(target)
            made[channel] = model.synth_partials(partials, rate, n) + model.synth_noise(
                bands, rate, n, seed=2
            )
            print(f"{event} {channel}: {model.numbers(partials, bands)} numbers")
        fitted = stereo(made)
        print(line(f"{event}: model on its target", score(stereo(every[event]), fitted, rate)))
        if event in HELD:
            held = real_play(demo, direct, rate, HELD[event], event == "hard")
            print(line(f"{event}: model on the held play", score(held, fitted, rate)))
    if args.rust:
        with open(args.rust, "w", encoding="utf-8") as f:
            f.write(rust_table(tables))


def cmd_floor(args) -> None:
    rate, demo, direct = load(args.demo, args.direct)
    for event, (a, b) in PAIRS.items():
        first, second = (real_play(demo, direct, rate, p, event == "hard") for p in (a, b))
        print(line(f"{event}: play against play", score(first, second, rate)))


def resample(x: np.ndarray, rate: int, to: int) -> np.ndarray:
    n = int(round(len(x) * to / rate))
    spec = np.fft.rfft(x)
    out = np.zeros(n // 2 + 1, complex)
    out[: min(len(out), len(spec))] = spec[: min(len(out), len(spec))]
    return np.fft.irfft(out, n) * n / len(x)


def cmd_compare(args) -> None:
    rate, demo, direct = load(args.demo, args.direct)
    render_rate, y = read_wav(args.render)
    y = np.stack([resample(y[:, i], render_rate, rate) for i in (0, -1)], axis=1)
    # The sound of this movement: from its onset after `--from` seconds.
    y = y[int(args.start * rate) :]
    y = y[onset(mid_side(y)["mid"]) :]
    references = {
        "held play": real_play(demo, direct, rate, HELD[args.event], args.event == "hard"),
        "fit target": stereo(targets(demo, direct, rate)[args.event]),
    }
    for name, reference in references.items():
        part = y[: len(reference)]
        part = np.pad(part, ((0, len(reference) - len(part)), (0, 0)))
        gain = np.sqrt(np.mean(reference**2) / np.mean(part**2))
        print(f"render scaled by {20 * np.log10(gain):.1f} dB to the {name}")
        print(line(f"{args.event}: render on {name}", score(reference, part * gain, rate)))


def main(argv=None) -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    fit = sub.add_parser("fit")
    fit.add_argument("demo")
    fit.add_argument("direct")
    fit.add_argument("--rust")
    floor = sub.add_parser("floor")
    floor.add_argument("demo")
    floor.add_argument("direct")
    cmp_ = sub.add_parser("compare")
    cmp_.add_argument("demo")
    cmp_.add_argument("direct")
    cmp_.add_argument("render")
    cmp_.add_argument("event", choices=list(HELD))
    cmp_.add_argument("--from", dest="start", type=float, default=0.0)
    args = ap.parse_args(argv)
    {"fit": cmd_fit, "floor": cmd_floor, "compare": cmd_compare}[args.cmd](args)


if __name__ == "__main__":
    main()
