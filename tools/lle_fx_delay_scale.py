#!/usr/bin/env python3
"""Which level words sit in front of the FX delay and which behind it, on the LLE.

The delay routine keeps a peak meter of its own input (context words `+7..+0xA`). This runs
`lle_golden` once as is and once per level word with that word changed, and compares the meter and
the host output: a word in front of the delay moves the meter, one behind it leaves the meter
bit-identical and moves only the output. `docs/research/fx-delay-bus-and-colour.md` s2.

    cargo build --release -p nord-tools --bin lle_golden
    python tools/lle_fx_delay_scale.py synth DIR --out OUT    # DIR: B3 Jazz Split
    python tools/lle_fx_delay_scale.py piano DIR --out OUT    # DIR: B3 Jazz Split
    python tools/lle_fx_delay_scale.py organ DIR --out OUT    # DIR: Vintage Vox J3

`DIR` is a golden directory with that program's `arm/eeprom-organ.bin` and `boot_log.jsonl`.
The piano unit has no signal in the harness: a constant (`DM(0xC279F)`, 0.25) is copied into the
sample chip's receive slots. Prints numbers only; nothing derived from the firmware is kept
outside `--out` (D20, D128).
"""

from __future__ import annotations

import argparse
import math
import os
import struct
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

import lle_tiers

TICKS = 3000
#: the stand-ins under which the ARM installs the FX stages and the tone chips reach FX core 1
ENV = {
    "NS4_LLE_BOOT_POOLS": "1",
    "NS4_LLE_FIR_ACCEL": "1",
    "NS4_LLE_CORE_ALIAS": "pno1:pno2",
    "NS4_LLE_STRIP_TX": "pno2:c0000:fx1:2",
}
#: the constant source (row 2 of FX core 1, 0.25) into slots 2, 3 of both sample chip frames
PIANO_SOURCE = ",".join(f"fx1:C279F:fx1:{slot}:2" for slot in ("C0236", "C0240", "B00B6", "B00C0"))


@dataclass(frozen=True)
class Word:
    """One level word: its addresses (left, right, ...) and the value to set."""

    label: str
    addrs: tuple[int, ...]
    value: float
    #: ticks between rewrites (the ARM puts some words back); 0 writes once
    every: int = 0


@dataclass(frozen=True)
class Unit:
    chip: str
    #: context word `I1` of the delay record
    context: int
    words: tuple[Word, ...]
    env: tuple[tuple[str, str], ...] = ()


UNITS = {
    "synth": Unit(
        "fx1",
        0xC1D0A,
        (
            Word("row 2 (0.25) x2", (0xC279F, 0xC27A0), 0.5),
            Word("row 7 (3.25) x2", (0xC27EA, 0xC27EB), 6.5),
            Word("layer level x4", (0xC28D1, 0xC28D2, 0xC28D3, 0xC28D4), 0.109368, 10),
        ),
    ),
    "piano": Unit(
        "fx1",
        0xC1E22,
        (
            Word("row 1 (1.14) x2", (0xC2790, 0xC2791), 2.28),
            Word("row 6 (2.5) x2", (0xC27DB, 0xC27DC), 5.0),
            Word("layer level x0.25", (0xC28A2, 0xC28A3, 0xC28A4, 0xC28A5), 0.25, 10),
        ),
        (("NS4_LLE_DM_COPY", PIANO_SOURCE),),
    ),
    "organ": Unit(
        "pno1",
        0xB289A,
        (
            Word("layer word (1.6) x0.5", (0xB2ECF, 0xB2ED0, 0xB2EDE, 0xB2EDF), 0.8, 50),
            Word("second word (1.3) x0.5", (0xB2FF0, 0xB2FF1), 0.65, 50),
        ),
    ),
}
#: offsets of the four peak meters (sends L R, filtered sends L R) from the context word
METERS = range(7, 11)


def poke_spec(chip: str, word: Word, ticks: int = TICKS) -> str:
    """The `NS4_LLE_DM_POKE` text that holds `word` at its value."""
    bits = struct.pack(">f", word.value).hex()
    when = range(100, ticks, word.every) if word.every else (100,)
    return ",".join(f"{chip}:{a:X}:{bits}:{t}" for t in when for a in word.addrs)


def meter_peak(trace: str, context: int) -> float:
    """Largest value of the meters of the record at `context` over a per tick DM trace."""
    peak = 0.0
    for line in trace.splitlines():
        part = line.split()
        if len(part) < 5 or part[1] != "dm":
            continue
        base = int(part[3].rstrip(":"), 16)
        for i, word in enumerate(part[4:]):
            if base + i - context in METERS:
                value = abs(struct.unpack(">f", bytes.fromhex(word))[0])
                if math.isfinite(value):
                    peak = max(peak, value)
    return peak


def wav_samples(data: bytes) -> list[float]:
    """Samples of a 32 bit float WAV."""
    if data[:4] != b"RIFF" or struct.unpack("<H", data[20:22])[0] != 3:
        raise ValueError("not a float WAV")
    body = data[data.index(b"data") + 8 :]
    return [v for (v,) in struct.iter_unpack("<f", body[: len(body) // 4 * 4])]


def rms_difference(a: list[float], b: list[float]) -> float:
    n = min(len(a), len(b))
    return math.sqrt(sum((x - y) ** 2 for x, y in zip(a[:n], b[:n], strict=True)) / max(n, 1))


def run(args, unit: Unit, out: Path, word: Word | None) -> tuple[float, list[float]]:
    out.mkdir(parents=True, exist_ok=True)
    env = os.environ | ENV | dict(unit.env)
    env["NS4_LLE_DM_TRACE"] = f"{unit.chip}:{unit.context:X}:16"
    env["NS4_LLE_DM_TRACE_FILE"] = str(out / "trace")
    if word:
        env["NS4_LLE_DM_POKE"] = poke_spec(unit.chip, word)
    cmd = [str(args.exe), "--dir", str(args.dir), "--scenario", "pno-key"]
    cmd += ["--ticks", str(TICKS), "--write", "--pins", str(out / "pins"), "--wav", str(out)]
    cmd += lle_tiers.flags()
    done = subprocess.run(cmd, env=env, capture_output=True, text=True, check=False)
    if done.returncode:
        raise RuntimeError(done.stderr[-2000:])
    wav = wav_samples((out / f"pno-key_{TICKS}.wav").read_bytes())
    return meter_peak((out / "trace").read_text(), unit.context), wav


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local images
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("unit", choices=sorted(UNITS))
    ap.add_argument("dir", type=Path)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--exe", type=Path, default=Path("target/release/lle_golden"))
    args = ap.parse_args(argv)
    unit = UNITS[args.unit]
    meter, wav = run(args, unit, args.out / "base", None)
    if not meter:
        print("the delay input is silent", file=sys.stderr)
        return 1
    print(f"{args.unit} delay input meter {meter:.6g}")
    for i, word in enumerate(unit.words):
        got, changed = run(args, unit, args.out / f"word{i}", word)
        print(
            f"{word.label:24s} meter x{got / meter:.4f}  "
            f"output difference {rms_difference(changed, wav):.4g}"
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
