#!/usr/bin/env python3
"""Derive the constants of the video pedal noise voicing from a recording (D1763).

The recording is third party and never committed; only the numbers printed here go into the
repository (D20), as `crates/nord-core/src/piano/pedal_noise/video_table.rs`.
The input is the audio of the Stage 4 Triple Pedal 2 demo. Source link, size and SHA-256:
docs/research/recording-sources-pedal-harpsichord.md.

    ffmpeg -i audio.m4a -vn -c:a pcm_s16le tp2.wav
    T=crates/nord-core/src/piano/pedal_noise/video_table.rs
    python tools/pedal_noise_fit.py fit tp2.wav --rust $T
    cargo fmt --all
    python tools/pedal_noise_fit.py compare tp2.wav render.wav hard

`fit` models each pedal sound as decaying partials, found with the matrix pencil method, plus
third-octave noise bands for what the partials leave, for the mid and the side channel on their
own. `compare` prints third-octave levels, envelope and stereo width of a render that holds one
such pedal movement, scaled so that both peak alike.
"""

from __future__ import annotations

import argparse
import wave

import numpy as np

# The pedal sounds in the Triple Pedal 2 demo: start and clean length in seconds (the narration
# starts after it). The pedal position on screen tells them apart: a jump down, a slow press
# (heard when the pedal arrives) and a jump up.
EVENTS = {"hard": (284.418, 2.15), "soft": (273.036, 1.45), "release": (286.665, 0.48)}
QUIET = (271.3, 272.9)
# `(partials, noise bands)` of each channel.
SIZES = {"mid": (48, 32), "side": (32, 24)}
# Where the envelopes are printed, seconds.
AT = (0, 0.05, 0.1, 0.2, 0.3, 0.45, 1, 1.4)
THIRD_OCTAVES = tuple(round(1000 * 2 ** (k / 3), 1) for k in range(-13, 10))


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


def decimate(x: np.ndarray, factor: int) -> np.ndarray:
    """Band limit in the frequency domain, then keep every `factor`th sample."""
    spec = np.fft.rfft(x, len(x) * 2)
    f = np.fft.rfftfreq(len(x) * 2)
    edge = 0.5 / factor
    spec *= np.clip((edge - f) / (0.1 * edge), 0.0, 1.0)
    return np.fft.irfft(spec)[: len(x) : factor]


def matrix_pencil(y: np.ndarray, rate: float, order: int) -> list[tuple[float, float, float]]:
    """`(hz, t60_s, amplitude at y[0])` of the decaying sinusoids in `y`."""
    pencil = len(y) // 3
    hankel = np.lib.stride_tricks.sliding_window_view(y, pencil + 1)
    _, _, vt = np.linalg.svd(hankel, full_matrices=False)
    v = vt[: 2 * order].T
    poles = np.linalg.eigvals(np.linalg.lstsq(v[:-1], v[1:], rcond=None)[0])
    poles = poles[(np.abs(poles) > 0.99) & (np.abs(poles) < 1.0005)]
    poles = np.where(np.abs(poles) >= 1.0, poles / np.abs(poles) * 0.99999, poles)
    vander = poles[None, :] ** np.arange(len(y))[:, None]
    amps = np.linalg.lstsq(vander, y.astype(complex), rcond=None)[0]
    out = []
    for p, a in zip(poles, amps):
        hz = float(np.angle(p) * rate / (2 * np.pi))
        if 30.0 < hz < 0.45 * rate:
            t60 = float(-6.907755 / (np.log(np.abs(p)) * rate))
            out.append((hz, t60, float(2 * np.abs(a))))
    return out


def pencil_modes(
    x: np.ndarray, rate: int, order: int, skip_s: float = 0.04
) -> list[tuple[float, float]]:
    """`(hz, t60_s)` of the decaying sinusoids in a sound that starts at its first sample."""
    factor = max(1, rate // 2000)
    low = decimate(x, factor)
    low_rate = rate / factor
    found = matrix_pencil(low[int(skip_s * low_rate) :], low_rate, order)
    return [(hz, t60) for hz, t60, _ in found if 0.25 < t60 < 12.0]


def synth_partials(partials, rate: int, n: int) -> np.ndarray:
    """The partials as the model starts them: at zero phase, every second one inverted so that
    they do not all peak together."""
    t = np.arange(1, n + 1) / rate
    y = np.zeros(n)
    for i, (hz, t60, amp) in enumerate(partials):
        y += (-1) ** i * amp * 10 ** (-3 * t / t60) * np.sin(2 * np.pi * hz * t)
    return y


def attack(n: int, rate: int, rise_s: float) -> np.ndarray:
    """Linear rise from silence over `rise_s`."""
    return np.minimum(np.arange(1, n + 1) / max(rise_s * rate, 1.0), 1.0)


def rise_time(x: np.ndarray, rate: int) -> float:
    """Seconds the sound takes to come within 3 dB of its loudest 10 ms in the first 150 ms."""
    w = int(0.01 * rate)
    level = [np.mean(x[i : i + w] ** 2) for i in range(0, int(0.15 * rate), w // 2)]
    first = int(np.argmax(np.array(level) >= 0.5 * max(level)))
    return (first * (w // 2) + w) / rate


def stft_power(x: np.ndarray, size: int = 4096, hop: int = 1024, bins: int = 750) -> np.ndarray:
    """Power spectrogram (frames x low `bins`) of Hann windows, the signal led by silence."""
    padded = np.concatenate([np.zeros(size - hop), x])
    frames = np.lib.stride_tricks.sliding_window_view(padded, size)[::hop]
    w = np.hanning(size)
    return (np.abs(np.fft.rfft(frames * w, axis=1)[:, :bins]) / w.sum()) ** 2


def noise_atom(hz: float, t60: float, rate: int, n: int, seed: int = 1) -> np.ndarray:
    """One third octave of noise with unit RMS at the start, decaying 60 dB in `t60`."""
    f = np.fft.rfftfreq(n, 1 / rate)
    spec = np.fft.rfft(np.random.default_rng(seed).standard_normal(n))
    spec[(f < hz * 2 ** (-1 / 6)) | (f >= hz * 2 ** (1 / 6))] = 0
    band = np.fft.irfft(spec, n)
    return band / (np.sqrt(np.mean(band**2)) + 1e-20) * 10 ** (-3 * np.arange(n) / rate / t60)


def nonnegative(atoms: np.ndarray, target: np.ndarray, floor: np.ndarray, steps: int) -> np.ndarray:
    """Non-negative weights with `weights @ atoms + floor` near `target` (Kullback-Leibler
    multiplicative updates, which also weigh the quiet cells)."""
    w = np.full(len(atoms), target.sum() / max(atoms.sum(), 1e-30))
    total = atoms.sum(axis=1) + 1e-30
    for _ in range(steps):
        w *= (atoms @ (target / (w @ atoms + floor + 1e-30))) / total
    return w


def fit_model(
    target, rate: int, modes, noise, floor_spec, count: int, bands: int, steps: int, rise_s=0.0
):
    """Picks the `count` partials and `bands` noise bands that carry most energy, then solves
    their levels together. Returns `(partials, bands)`."""
    n = len(target)
    spec = stft_power(target).ravel()
    floor = np.tile(floor_spec, len(spec) // len(floor_spec))
    ramp = attack(n, rate, rise_s)
    atoms = [
        stft_power(ramp * synth_partials([(hz, t60, 1.0)], rate, n)).ravel() for hz, t60 in modes
    ]
    atoms += [stft_power(ramp * noise_atom(hz, t60, rate, n)).ravel() for hz, t60 in noise]
    atoms = np.array(atoms)
    weights = nonnegative(atoms, spec, floor, steps)
    energy = weights * atoms.sum(axis=1)
    k = len(modes)
    keep = sorted(np.argsort(energy[:k])[::-1][:count].tolist())
    keep += sorted((k + np.argsort(energy[k:])[::-1][:bands]).tolist())
    weights = nonnegative(atoms[keep], spec, floor, steps)
    partials, out = [], []
    for i, w in zip(keep, weights):
        if i < k:
            partials.append((*modes[i], float(np.sqrt(w))))
        else:
            out.append((noise[i - k][0], float(np.sqrt(w)), noise[i - k][1]))
    return sorted(partials), sorted(out)


def band_powers(x: np.ndarray, rate: int) -> np.ndarray:
    """Mean square of a segment in each third octave."""
    nfft = max(1 << 16, len(x))
    spec = np.abs(np.fft.rfft(x, nfft)) ** 2 * 2 / (nfft * max(len(x), 1))
    f = np.fft.rfftfreq(nfft, 1 / rate)
    return np.array(
        [spec[(f >= c * 2 ** (-1 / 6)) & (f < c * 2 ** (1 / 6))].sum() for c in THIRD_OCTAVES]
    )


def db(power) -> np.ndarray:
    return 10 * np.log10(np.asarray(power) + 1e-14)


def synth_noise(bands, rate: int, n: int) -> np.ndarray:
    y = np.zeros(n)
    for i, (hz, rms, t60) in enumerate(bands):
        y += rms * noise_atom(hz, t60, rate, n, seed=i + 2)
    return y


def envelope(x: np.ndarray, rate: int, at):
    """50 ms RMS in dB at the times that fit in the signal."""
    w = int(0.05 * rate)
    starts = [int(t * rate) for t in at]
    return [float(db(np.mean(x[i : i + w] ** 2))) for i in starts if i + w <= len(x)]


def windows(seconds: float) -> list[tuple[float, float]]:
    """The time windows a sound of that length is scored in."""
    all_windows = ((0.0, 0.3), (0.3, 1.0), (1.0, 2.0))
    return [(lo, min(hi, seconds)) for lo, hi in all_windows if lo < seconds - 0.1]


def table_error(a: np.ndarray, b: np.ndarray, rate: int, floor: np.ndarray) -> float:
    """Mean absolute third-octave error in dB over the windows, weighted to audible bands."""
    total, weight = 0.0, 0.0
    for lo, hi in windows(len(a) / rate):
        s = slice(int(lo * rate), int(hi * rate))
        ta, tb = band_powers(a[s], rate), band_powers(b[s], rate)
        # Bands 50 dB under the window's strongest one, or in the noise, count for little.
        w = np.clip((db(ta) - db(ta).max() + 50) / 50, 0.05, 1) * (ta > 2 * floor)
        total += float(np.sum(w * np.abs(db(ta) - db(tb + floor))))
        weight += float(np.sum(w))
    return total / max(weight, 1e-9)


def rust_table(events) -> str:
    """`events`: `{(event, channel): (partials, bands, rise_s)}`."""
    out = [
        "//! Constants of the video voicing, printed by `tools/pedal_noise_fit.py fit` (D1763).",
        "//!",
        "//! EMPIRICAL: derived from three pedal sounds in the audio of a Stage 4 Triple Pedal 2",
        "//! demo (source, size and SHA-256:",
        "//! `docs/research/recording-sources-pedal-harpsichord.md`). Derived numbers only, no",
        "//! audio. Amplitudes are in full scale units of the recording; `side` is `(L - R) / 2`.",
        "",
        "use super::Sound;",
    ]
    for (event, channel), (partials, bands, rise_s) in events.items():
        out += [
            "",
            "#[rustfmt::skip]",
            f"pub(super) const {event.upper()}_{channel.upper()}: Sound = Sound {{",
            f"    rise_s: {rise_s:.3f},",
            "    partials: &[",
        ]
        out += [f"        ({hz:.2f}, {t60:.3f}, {amp:.6f})," for hz, t60, amp in partials]
        out += ["    ],", "    bands: &["]
        out += [f"        ({hz:.1f}, {rms:.7f}, {t60:.3f})," for hz, rms, t60 in bands]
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
        "            let bands = sound.bands.iter().map(|&(hz, rms, t60)| (hz, t60, rms));",
        "            for (hz, t60, amp) in sound.partials.iter().copied().chain(bands) {",
        "                assert!(hz > 30.0 && hz < 12_000.0 && t60 > 0.0 && t60 <= 12.0);",
        "                assert!((0.0..1.0).contains(&amp));",
        "            }",
        "        }",
        "    }",
        "}",
        "",
    ]
    return "\n".join(out)


def fit_channel(target, rate: int, floor, floor_spec, sizes, rise_s, order, steps):
    """`(partials, bands, model, error_db)` of one channel of one sound."""
    modes = pencil_modes(target, rate, order)
    noise = [(hz, t60) for hz in THIRD_OCTAVES if hz >= 90 for t60 in (0.3, 0.7, 1.6, 4.0)]
    chosen, noisy = fit_model(target, rate, modes, noise, floor_spec, *sizes, steps, rise_s)
    n = len(target)
    model = synth_partials(chosen, rate, n) + synth_noise(noisy, rate, n)
    model *= attack(n, rate, rise_s)
    return chosen, noisy, model, table_error(target, model, rate, floor)


def event_signals(x: np.ndarray, rate: int, event: str) -> dict[str, np.ndarray]:
    start, seconds = EVENTS[event]
    return mid_side(x[int(start * rate) : int((start + seconds) * rate)])


def cmd_fit(args) -> None:
    rate, x = read_wav(args.recording)
    quiet = mid_side(x[int(QUIET[0] * rate) : int(QUIET[1] * rate)])
    tables = {}
    for event in EVENTS:
        signals = event_signals(x, rate, event)
        rise_s = rise_time(signals["mid"], rate)
        print(f"{event}: rise {rise_s * 1000:.0f} ms")
        for channel, target in signals.items():
            floor = band_powers(quiet[channel], rate)
            floor_spec = stft_power(quiet[channel])[4:-1].mean(axis=0)
            partials, bands, model, err = fit_channel(
                target, rate, floor, floor_spec, SIZES[channel], rise_s, args.order, args.steps
            )
            tables[(event, channel)] = (partials, bands, rise_s)
            print(f"{event} {channel}: {len(partials)} partials, {len(bands)} bands, {err:.2f} dB")
            print("  envelope recording", [round(v) for v in envelope(target, rate, args.at)])
            print("  envelope model    ", [round(v) for v in envelope(model, rate, args.at)])
            peaks = [db(np.abs(v).max() ** 2) for v in (target, model)]
            print(f"  peak recording {peaks[0]:.1f}, model {peaks[1]:.1f}")
    if args.rust:
        with open(args.rust, "w", encoding="utf-8") as f:
            f.write(rust_table(tables))


def resample(x: np.ndarray, rate: int, to: int) -> np.ndarray:
    n = int(round(len(x) * to / rate))
    spec = np.fft.rfft(x)
    out = np.zeros(n // 2 + 1, complex)
    out[: min(len(out), len(spec))] = spec[: min(len(out), len(spec))]
    return np.fft.irfft(out, n) * n / len(x)


def width_db(signals) -> float:
    """Side power against mid power."""
    return float(db(np.mean(signals["side"] ** 2)) - db(np.mean(signals["mid"] ** 2)))


def cmd_compare(args) -> None:
    rate, x = read_wav(args.recording)
    target = event_signals(x, rate, args.event)
    render_rate, y = read_wav(args.render)
    y = np.stack([resample(y[:, i], render_rate, rate) for i in (0, -1)], axis=1)
    # The sound of this movement: from its onset after `--from` seconds.
    y = y[int(args.start * rate) :]
    # Both cut at their own onset, so that they line up.
    cut = onset(target["mid"])
    target = {k: v[cut:] for k, v in target.items()}
    n = len(target["mid"])
    y = y[onset(mid_side(y)["mid"]) :][:n]
    model = {k: np.pad(v, (0, n - len(v))) for k, v in mid_side(y).items()}
    gain_db = db(np.abs(target["mid"]).max() ** 2) - db(np.abs(model["mid"]).max() ** 2)
    model = {k: v * 10 ** (gain_db / 20) for k, v in model.items()}
    print(f"render scaled by {gain_db:.1f} dB")
    quiet = mid_side(x[int(QUIET[0] * rate) : int(QUIET[1] * rate)])
    print("third octave Hz " + " ".join(f"{h:6.0f}" for h in THIRD_OCTAVES))
    for lo, hi in windows(n / rate):
        s = slice(int(lo * rate), int(hi * rate))
        for name, sig in (("recording", target), ("render", model)):
            values = db(band_powers(sig["mid"][s], rate))
            print(f"{lo:.1f}-{hi:.1f} s {name:9s} " + " ".join(f"{v:6.0f}" for v in values))
    for channel in target:
        floor = band_powers(quiet[channel], rate)
        err = table_error(target[channel], model[channel], rate, floor)
        print(f"{channel}: mean third-octave error {err:.2f} dB")
        print("  envelope recording", [round(v) for v in envelope(target[channel], rate, args.at)])
        print("  envelope render   ", [round(v) for v in envelope(model[channel], rate, args.at)])
    print(f"side against mid: recording {width_db(target):.1f} dB, render {width_db(model):.1f} dB")


def main(argv=None) -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    fit = sub.add_parser("fit")
    fit.add_argument("recording")
    fit.add_argument("--rust")
    fit.add_argument("--order", type=int, default=120)
    fit.add_argument("--steps", type=int, default=150)
    cmp_ = sub.add_parser("compare")
    cmp_.add_argument("recording")
    cmp_.add_argument("render")
    cmp_.add_argument("event", choices=list(EVENTS))
    cmp_.add_argument("--from", dest="start", type=float, default=0.0)
    for p in (fit, cmp_):
        p.add_argument("--at", type=float, nargs="+", default=list(AT))
    args = ap.parse_args(argv)
    (cmd_fit if args.cmd == "fit" else cmd_compare)(args)


if __name__ == "__main__":
    main()
