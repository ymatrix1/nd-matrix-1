#!/usr/bin/env python3
"""The firmware's synth vibrato: depth parameter, delay words and measured pitch.

Evidence: `docs/research/synth-vibrato-law.md`. Only numbers are printed; nothing from the
firmware is written to disk.

    C=target/fw_unpacked
    # the fitted fade law against the ARM's own words
    python tools/arm_vibrato.py law $C/bank0_CODE.bin
    # the depth parameter the ARM sends while the wheel and aftertouch move (needs unicorn)
    uv run --with unicorn python tools/arm_vibrato.py depth $C/bank0_CODE.bin $C/bank0_SRAM.bin \
        --eeprom target/oled/eeprom.bin --program SmoothLead.ns4p --mode 3 --amount 25
    # a patched program for the LLE, and the pitch fit of its synth tap
    python tools/arm_vibrato.py patch SmoothLead.ns4p out.ns4p --mode 1 --amount 25
    uv run --with scipy python tools/arm_vibrato.py fit pno-key_60000_pno2.wav
"""

from __future__ import annotations

import argparse
import struct
from pathlib import Path

import numpy as np
from arm_arp_flag_trace import set_bits

CODE_BASE = 0xC0000000
# VERIFIED (listing): the delay handler `0xC00175BC` indexes two 31-word tables with D.
START_WORDS, STEP_WORDS = 0xC027A928, 0xC027A9A4
SET_STRIP_PARAMETER = 0xC0017088  # VERIFIED (listing): `set(obj, id, &q16_value)`
DEPTH_PARAMETER = 0x35
PASS_HZ = 43_402.344 / 2  # one DSP pass per two SY frames
# `.ns4p` layer A fields: (first bit, width).
FIELDS = {
    "mode": (3320, 3),
    "delay": (3620, 5),
    "rate": (4813, 7),
    "amount": (4820, 6),
    "lfo_amount": (4636, 7),
    "filter_on": (4812, 1),
}
# Controller messages of the depth probe: (label, status bytes before the value).
CONTROLLERS = (("wheel", (0xB0, 1)), ("aftertouch", (0xD0,)), ("pedal", (0xB0, 11)))
LEVELS = (1, 32, 64, 127, 0)


def fade_seconds(d: int) -> float:
    """The fitted fade-in time of delay setting `d` (`1..=30`); `synth/fw_vibrato.rs`."""
    return 0.149994 + d * (0.0235313 + d * (0.000788671 - d * 0.0000265078))


def depth_parameter(source: int, amount: int) -> int:
    """`floor(source * amount / 50)`, the ARM's depth parameter (`0..=127`)."""
    return source * amount // 50


def step_word(d: int) -> float:
    """The per-pass gain step (DSP word 60) of the fitted fade."""
    return 2**26 / (fade_seconds(d) * PASS_HZ)


def start_word(d: int) -> float:
    """The start level (DSP word 59): the gain is zero until `0.1 d` seconds."""
    return -(2**25 + step_word(d) * d * 0.1 * PASS_HZ)


def law_errors(start: list[int], step: list[int]) -> tuple[float, float]:
    """Largest relative errors of `(start, step)` words for `d = 1..=30` (lists from `d = 0`)."""
    signed = [w - (1 << 32) if w >> 31 else w for w in start]
    worst_start = max(abs(start_word(d) - signed[d]) / abs(signed[d]) for d in range(1, 31))
    worst_step = max(abs(step_word(d) - step[d]) / step[d] for d in range(1, 31))
    return worst_start, worst_step


def words_at(image: bytes, address: int, count: int) -> list[int]:
    return list(struct.unpack_from(f"<{count}I", image, address - CODE_BASE))


def patch(data: bytes, **fields: int) -> bytes:
    """`data` (a `.ns4p`) with the named layer A fields set."""
    for name, value in fields.items():
        data = set_bits(data, *FIELDS[name], value)
    return data


def fit_vibrato(samples: np.ndarray, rate_hz: float, carrier: float) -> tuple[float, float]:
    """`(vibrato Hz, peak cents)` of a tone near `carrier` Hz with a sine vibrato."""
    spectrum = np.fft.fft(samples)
    freqs = np.fft.fftfreq(len(samples), 1 / rate_hz)
    band = (freqs > carrier * 0.7) & (freqs < carrier * 1.4)
    analytic = np.fft.ifft(np.where(band, 2.0, 0.0) * spectrum)
    pitch = np.diff(np.unwrap(np.angle(analytic))) * rate_hz / (2 * np.pi)
    window = int(rate_hz * 0.01)
    pitch = np.convolve(pitch, np.ones(window) / window, "same")
    envelope = np.abs(analytic[1:])
    loud = np.flatnonzero(envelope > envelope.max() * 0.3)
    first, last = loud[0] + int(0.1 * rate_hz), loud[-1] - int(0.1 * rate_hz)
    cents = 1200 * np.log2(pitch[first:last] / carrier)
    t = np.arange(first, last) / rate_hz
    best = (np.inf, 0.0, 0.0)
    for hz in np.arange(2.0, 9.0, 0.01):
        basis = np.stack([np.sin(2 * np.pi * hz * t), np.cos(2 * np.pi * hz * t)], 1)
        basis = np.column_stack([basis, np.ones_like(t)])
        solution = np.linalg.lstsq(basis, cents, rcond=None)[0]
        error = float(np.linalg.norm(basis @ solution - cents))
        if error < best[0]:
            # the 10 ms moving average attenuates a sine of `hz`
            peak = float(np.hypot(*solution[:2]) / np.sinc(hz * 0.01))
            best = (error, float(hz), peak)
    return best[1], best[2]


def depth(ns) -> list[tuple[str, int, list[int]]]:  # noqa: ANN001  # pragma: no cover - firmware
    """`(controller, value, depth parameters sent)` while a note is held."""
    import arm_sy_voice as sv
    import arm_voice_mode as vm

    program = patch(ns.program.read_bytes(), mode=ns.mode, amount=ns.amount)
    session, rig = vm.boot(ns.image, ns.sram, ns.eeprom.read_bytes(), program)
    emu = session.emu
    seen: list[int] = []

    def entry(_uc, _a, _s, _u) -> None:  # noqa: ANN001
        if emu.reg(1) == DEPTH_PARAMETER:
            seen.append(emu.read32(emu.reg(2)) >> 16)

    emu.uc.hook_add(emu._u.UC_HOOK_CODE, entry, begin=SET_STRIP_PARAMETER, end=SET_STRIP_PARAMETER)

    def send(data: bytes) -> list[int]:
        seen.clear()
        rig.send(data)
        for _ in range(100):
            rig.tick(1)
            sv.pump(emu)
            emu.clear_messages()
        return sorted(set(seen))

    send(bytes([0x90, 69, 100]))
    return [(name, v, send(bytes([*head, v]))) for name, head in CONTROLLERS for v in LEVELS]


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="command", required=True)
    sub.add_parser("law").add_argument("image", type=Path)
    p = sub.add_parser("depth")
    p.add_argument("image", type=Path)
    p.add_argument("sram", type=Path)
    p.add_argument("--eeprom", type=Path, required=True)
    p.add_argument("--program", type=Path, required=True)
    p.add_argument("--mode", type=int, required=True, help="3 WHL, 4 A.T., 5 PED")
    p.add_argument("--amount", type=int, default=25)
    p = sub.add_parser("patch")
    p.add_argument("program", type=Path)
    p.add_argument("out", type=Path)
    for name in FIELDS:
        p.add_argument(f"--{name.replace('_', '-')}", type=int)
    p = sub.add_parser("fit")
    p.add_argument("wav", type=Path, nargs="+")
    p.add_argument("--carrier", type=float, default=440.0)
    ns = ap.parse_args(argv)
    if ns.command == "law":
        image = ns.image.read_bytes()
        start, step = law_errors(words_at(image, START_WORDS, 31), words_at(image, STEP_WORDS, 31))
        print(f"D 1..30: max relative error start {start:.1e}, step {step:.1e}")
    elif ns.command == "depth":  # pragma: no cover - needs the local firmware
        for name, value, sent in depth(ns):
            print(name, value, sent)
    elif ns.command == "patch":
        values = {n: getattr(ns, n) for n in FIELDS if getattr(ns, n) is not None}
        ns.out.write_bytes(patch(ns.program.read_bytes(), **values))
    else:  # pragma: no cover - needs scipy
        from scipy.io import wavfile

        for path in ns.wav:
            rate, samples = wavfile.read(path)
            mono = samples if samples.ndim == 1 else samples[:, 0]
            hz, peak = fit_vibrato(mono.astype(float), rate, ns.carrier)
            print(f"{path}: vibrato {hz:.2f} Hz, peak {peak:.2f} cents")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
