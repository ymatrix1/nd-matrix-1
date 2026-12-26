#!/usr/bin/env python3
"""Derive the constants of the video pedal noise voicing from a recording (D1763).

The recording is third party and never committed; only the numbers printed here go into the
repository (D20), as `crates/nord-core/src/piano/pedal_noise/video_table.rs`.
Source file, size and SHA-256: docs/research/recording-sources-pedal-harpsichord.md.

    ffmpeg -i IMG_0158.mov -vn -ac 1 -ar 44100 -c:a pcm_s16le video.wav
    python tools/pedal_noise_fit.py fit video.wav --rust video_table.rs
    python tools/pedal_noise_fit.py compare video.wav render.wav chord.wav

`fit` models the thud (the sound with no foot on the pedal) as decaying partials, found with the
matrix pencil method, plus third-octave noise bands for what the partials leave. `compare` prints
third-octave levels, the envelope and the level against the chord of a render holding one hard
press, scaled so that both chords peak alike.
"""

from __future__ import annotations

import argparse
import wave

import numpy as np

# Where the two thuds and the reference chord are in IMG_0158.mov, seconds.
THUDS = ((20.6, 21.0), (23.0, 23.5))
QUIET = (19.0, 20.4)
CHORDS = ((1.55, 2.9), (8.4, 9.9))
FIT_SECONDS = 2.2
THIRD_OCTAVES = tuple(round(1000 * 2 ** (k / 3), 1) for k in range(-13, 10))


def read_wav(path: str) -> tuple[int, np.ndarray]:
    """Mono float samples of a 16-bit PCM or 32-bit float WAV."""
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
    return rate, x.reshape(-1, channels).mean(axis=1)


def write_wav(path: str, rate: int, x: np.ndarray) -> None:
    with wave.open(path, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(rate)
        w.writeframes((np.clip(x, -1, 1) * 32767).astype("<i2").tobytes())


def onset(x: np.ndarray, rate: int, window: tuple[float, float], share: float = 0.1) -> int:
    """First sample of the window above `share` of the window's peak."""
    a, b = int(window[0] * rate), int(window[1] * rate)
    s = np.abs(x[a:b])
    return a + int(np.argmax(s > s.max() * share))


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
    x: np.ndarray, rate: int, start: int, order: int, skip_s: float = 0.04
) -> list[tuple[float, float]]:
    """`(hz, t60_s)` of the decaying sinusoids in the sound starting at sample `start`."""
    factor = max(1, rate // 2000)
    low = decimate(x[start : start + int((skip_s + FIT_SECONDS) * rate)], factor)
    low_rate = rate / factor
    found = matrix_pencil(low[int(skip_s * low_rate) :], low_rate, order)
    return [(hz, t60) for hz, t60, _ in found if 0.08 < t60 < 12.0]


def synth_partials(partials, rate: int, n: int) -> np.ndarray:
    """The partials as the model starts them: at zero phase, every second one inverted so that
    they do not all peak together."""
    t = np.arange(1, n + 1) / rate
    y = np.zeros(n)
    for i, (hz, t60, amp) in enumerate(partials):
        y += (-1) ** i * amp * 10 ** (-3 * t / t60) * np.sin(2 * np.pi * hz * t)
    return y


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


def fit_model(target, rate: int, modes, noise, floor_spec, count: int, bands: int, steps: int):
    """Picks the `count` partials and `bands` noise bands that carry most energy, then solves
    their levels together. Returns `(partials, bands)`."""
    n = len(target)
    spec = stft_power(target).ravel()
    floor = np.tile(floor_spec, len(spec) // len(floor_spec))
    atoms = [stft_power(synth_partials([(hz, t60, 1.0)], rate, n)).ravel() for hz, t60 in modes]
    atoms += [stft_power(noise_atom(hz, t60, rate, n)).ravel() for hz, t60 in noise]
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


def envelope(x: np.ndarray, rate: int, at=(0, 0.05, 0.1, 0.2, 0.3, 0.5, 0.75, 1, 1.5, 2)):
    w = int(0.05 * rate)
    return [float(db(np.mean(x[int(t * rate) : int(t * rate) + w] ** 2))) for t in at]


def rust_table(partials, bands) -> str:
    out = [
        "//! Constants of the video voicing, printed by `tools/pedal_noise_fit.py fit` (D1763).",
        "//!",
        "//! EMPIRICAL: derived from the two thuds with no foot on the pedal in a phone video of a",
        "//! Stage 4 (source, size and SHA-256:",
        "//! `docs/research/recording-sources-pedal-harpsichord.md`). Derived numbers only, no",
        "//! audio. Amplitudes are in full scale units of the recording.",
        "",
        "/// `(frequency Hz, time to -60 dB s, amplitude)` of each partial.",
        "#[rustfmt::skip]",
        f"pub(super) const PARTIALS: [(f32, f32, f32); {len(partials)}] = [",
    ]
    out += [f"    ({hz:.2f}, {t60:.3f}, {amp:.6f})," for hz, t60, amp in partials]
    out += [
        "];",
        "",
        "/// `(centre Hz, RMS at the start, time to -60 dB s)` of each third-octave noise band.",
        "#[rustfmt::skip]",
        f"pub(super) const BANDS: [(f32, f32, f32); {len(bands)}] = [",
    ]
    out += [f"    ({hz:.1f}, {rms:.7f}, {t60:.3f})," for hz, rms, t60 in bands]
    out += [
        "];",
        "",
        "#[cfg(test)]",
        "mod tests {",
        "    use super::*;",
        "",
        "    #[test]",
        "    fn the_table_is_sorted_and_in_range() {",
        "        assert!(PARTIALS.windows(2).all(|w| w[0].0 <= w[1].0));",
        "        assert!(BANDS.windows(2).all(|w| w[0].0 <= w[1].0));",
        "        let bands = BANDS.map(|(hz, rms, t60)| (hz, t60, rms));",
        "        for (hz, t60, amp) in PARTIALS.into_iter().chain(bands) {",
        "            assert!(hz > 30.0 && hz < 12_000.0 && t60 > 0.0 && t60 <= 12.0);",
        "            assert!((0.0..1.0).contains(&amp));",
        "        }",
        "    }",
        "}",
        "",
    ]
    return "\n".join(out)


def thud(x: np.ndarray, rate: int, n: int) -> tuple[np.ndarray, list[int]]:
    starts = [onset(x, rate, w) for w in THUDS]
    return (x[starts[0] : starts[0] + n] + x[starts[1] : starts[1] + n]) / 2, starts


def table_error(a: np.ndarray, b: np.ndarray, rate: int, floor: np.ndarray) -> float:
    """Mean absolute third-octave error in dB over three windows, weighted to audible bands."""
    total, weight = 0.0, 0.0
    for lo, hi in ((0.0, 0.3), (0.3, 1.0), (1.0, 2.0)):
        s = slice(int(lo * rate), int(hi * rate))
        ta, tb = band_powers(a[s], rate), band_powers(b[s], rate)
        # Bands 40 dB under the window's strongest one, or in the noise, count for little.
        w = np.clip((db(ta) - db(ta).max() + 50) / 50, 0.05, 1) * (ta > 2 * floor)
        total += float(np.sum(w * np.abs(db(ta) - db(tb + floor))))
        weight += float(np.sum(w))
    return total / weight


def cmd_fit(args) -> None:
    rate, x = read_wav(args.video)
    n = int(FIT_SECONDS * rate)
    target, _ = thud(x, rate, n)
    quiet = x[int(QUIET[0] * rate) : int(QUIET[1] * rate)]
    floor = band_powers(quiet, rate)
    floor_spec = stft_power(quiet)[4:-1].mean(axis=0)
    modes = pencil_modes(target, rate, 0, args.order)
    noise = [(hz, t60) for hz in THIRD_OCTAVES if hz >= 90 for t60 in (0.12, 0.4, 1.2, 4.0)]
    best = None
    for count, bands in [(c, b) for c in args.counts for b in args.bands]:
        partials, chosen = fit_model(
            target, rate, modes, noise, floor_spec, count, bands, args.steps
        )
        full = synth_partials(partials, rate, n) + synth_noise(chosen, rate, n)
        err = table_error(target, full, rate, floor)
        print(f"partials {count:3d}, noise bands {bands:3d}: third-octave error {err:.2f} dB")
        # A bigger model must earn its cost.
        if best is None or err < best[0] - 0.1:
            best = (err, partials, chosen, full)
    err, partials, bands, full = best
    print(f"kept {len(partials)} partials, {len(bands)} bands, error {err:.2f} dB")
    print("envelope recording", [round(v) for v in envelope(target, rate)])
    print("envelope model    ", [round(v) for v in envelope(full, rate)])
    peaks = [db(np.abs(v).max() ** 2) for v in (target, full)]
    print(f"peak recording {peaks[0]:.1f}, model {peaks[1]:.1f}")
    if args.rust:
        with open(args.rust, "w", encoding="utf-8") as f:
            f.write(rust_table(partials, bands))
    if args.wav:
        write_wav(args.wav, rate, full)


def resample(x: np.ndarray, rate: int, to: int) -> np.ndarray:
    n = int(round(len(x) * to / rate))
    spec = np.fft.rfft(x)
    out = np.zeros(n // 2 + 1, complex)
    out[: min(len(out), len(spec))] = spec[: min(len(out), len(spec))]
    return np.fft.irfft(out, n) * n / len(x)


def cmd_compare(args) -> None:
    rate, x = read_wav(args.video)
    render_rate, y = read_wav(args.render)
    y = resample(y, render_rate, rate)
    chord_rate, c = read_wav(args.chord)
    c = resample(c, chord_rate, rate)
    video_chord = np.mean(
        [db(np.abs(x[int(a * rate) : int(b * rate)]).max() ** 2) for a, b in CHORDS]
    )
    gain_db = video_chord - db(np.abs(c[: int(1.25 * rate)]).max() ** 2)
    y *= 10 ** (gain_db / 20)
    n = int(FIT_SECONDS * rate)
    target, _ = thud(x, rate, n)
    start = onset(y, rate, (0.0, len(y) / rate))
    model = y[start : start + n]
    floor = band_powers(x[int(QUIET[0] * rate) : int(QUIET[1] * rate)], rate)
    print("third octave Hz " + " ".join(f"{h:6.0f}" for h in THIRD_OCTAVES))
    for lo, hi in ((0.0, 0.3), (0.3, 1.0), (1.0, 2.0)):
        s = slice(int(lo * rate), int(hi * rate))
        print(
            f"{lo:.1f}-{hi:.1f} s video "
            + " ".join(f"{v:6.0f}" for v in db(band_powers(target[s], rate)))
        )
        print(
            f"{lo:.1f}-{hi:.1f} s model "
            + " ".join(f"{v:6.0f}" for v in db(band_powers(model[s], rate)))
        )
    print(f"mean third-octave error {table_error(target, model, rate, floor):.2f} dB")
    print("envelope video", [round(v) for v in envelope(target, rate)])
    print("envelope model", [round(v) for v in envelope(model, rate)])
    for name, sig in (("video", target), ("model", model)):
        print(
            f"{name}: peak against the chord {db(np.abs(sig).max() ** 2) - video_chord:.1f} dB, "
            f"RMS of 300 ms {db(np.mean(sig[: int(0.3 * rate)] ** 2)) - video_chord:.1f} dB"
        )


def main(argv=None) -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    fit = sub.add_parser("fit")
    fit.add_argument("video")
    fit.add_argument("--rust")
    fit.add_argument("--wav")
    fit.add_argument("--order", type=int, default=120)
    fit.add_argument("--steps", type=int, default=150)
    fit.add_argument("--counts", type=int, nargs="+", default=[32, 48, 64, 96])
    fit.add_argument("--bands", type=int, nargs="+", default=[16, 32, 48])
    cmp_ = sub.add_parser("compare")
    cmp_.add_argument("video")
    cmp_.add_argument("render")
    cmp_.add_argument("chord", help="render of the chord alone, the level reference")
    args = ap.parse_args(argv)
    (cmd_fit if args.cmd == "fit" else cmd_compare)(args)


if __name__ == "__main__":
    main()
