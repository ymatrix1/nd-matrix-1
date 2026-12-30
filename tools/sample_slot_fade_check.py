#!/usr/bin/env python3
"""How the SY chip changes the octave slot of a Legato sample voice, read off its store trace.

Takes a plain case of `sample_pitch_native` (one SAMPLE layer A, no voice mode, glide, vibrato or
tune, a sample whose zones differ per octave), holds a key, plays one an octave up and lets it go
again, and reads what the SY chip writes into its first four voice records:

* the gain words `rec + 0x08` (left) and `+0x09` (right) of every frame: the shape and length of
  the change of slot;
* the step word `rec + 0x2D`: how fast a slot that does not play reads its zone.

A second run at Unison 1 reads which of the two gain words gets the larger side of the pan pair.
See `docs/research/synth-sample-slot-fade.md`.

    uv run python tools/sample_slot_fade_check.py target/sample_pitch/cases.jsonl target/lledir \\
        --slug SLUG

The inputs name vendor programs and sounds: keep them out of the repository (D20).
"""

from __future__ import annotations

import argparse
import json
import struct
import subprocess
import tempfile
from pathlib import Path

import lle_tiers
import sample_follow_check as sfc
import sample_pitch_census as spc

BASE, STRIDE, SLOTS = 0x92400, 0x38, 4
GAIN_LEFT, GAIN_RIGHT, STEP = 0x08, 0x09, 0x2D
GAIN_PC, STEP_PC = 0x1C0700, 0x1C06F7
UNITY_STEP = 0x200_0000  # one source frame per SY frame
FRAME_RATE = 43_402.34375
#: share of the change a gain word moves per frame (`SLOT_RAMP_PER_FRAME` of the port)
RAMP_PER_FRAME = 0.004651
#: frames of a change: 215 full steps and the rest
RAMP_FRAMES = 216
TICKS_A, TICKS_B, TICKS_OFF, TICKS_END = 2000, 2600, 3200, 3800
#: relative spread allowed on the steps of a linear ramp (single precision)
TOLERANCE = 1e-3


def word_f32(word: int) -> float:
    return struct.unpack("<f", struct.pack("<I", word))[0]


def series(rows: str, pc: int, offset: int) -> list[list[int]]:
    """Per slot, the words `pc` wrote at record offset `offset`, one per frame."""
    out: list[list[int]] = [[] for _ in range(SLOTS)]
    for line in rows.splitlines():
        _, at, address, value = line.split()
        slot, off = divmod(int(address, 16) - BASE, STRIDE)
        if int(at, 16) == pc and off == offset and 0 <= slot < SLOTS:
            out[slot].append(int(value, 16))
    return out


def ramps(gain: list[float], start: int) -> list[tuple[int, int, float, float]]:
    """Every ramp from frame `start` on: `(first frame, frames, from, to)`. A ramp is a run of
    changes of one sign; a single-frame change is a jump (note on), not a ramp."""
    found = []
    i = max(start, 1)
    while i < len(gain):
        if gain[i] == gain[i - 1]:
            i += 1
            continue
        up, j = gain[i] > gain[i - 1], i
        while j < len(gain) and gain[j] != gain[j - 1] and (gain[j] > gain[j - 1]) == up:
            j += 1
        if j - i > 1:
            found.append((i, j - i, gain[i - 1], gain[j - 1]))
        i = j
    return found


def linear(gain: list[float], ramp: tuple[int, int, float, float]) -> bool:
    """Every frame of `ramp` but the last moves [`RAMP_PER_FRAME`] of the whole change."""
    first, frames, a, b = ramp
    want = (b - a) * RAMP_PER_FRAME
    steps = (gain[k] - gain[k - 1] for k in range(first, first + frames - 1))
    return all(abs(d - want) <= TOLERANCE * abs(want) for d in steps)


def note_on(steps: list[int]) -> int:
    """First frame whose step word is not zero."""
    return next((i for i, s in enumerate(steps) if s), len(steps))


def idle_until_switch(steps: list[int], on: int, switch: int) -> bool:
    """A slot that does not play steps exactly one source frame per frame until the switch."""
    held = steps[on + 2 : switch]
    return bool(held) and all(s == UNITY_STEP for s in held)


def check_switch(rows: str) -> list[tuple[str, bool]]:
    """The verdicts of the Legato run."""
    gains = [[word_f32(w) for w in s] for s in series(rows, GAIN_PC, GAIN_LEFT)]
    steps = series(rows, STEP_PC, STEP)
    on = note_on(steps[0])
    # past the boot ramp to silence and the jump of the note on
    old, new = (ramps(g, on + 8) for g in gains[:2])
    verdicts = [("both slots ramp twice", len(old) == 2 and len(new) == 2)]
    if not verdicts[0][1]:
        return verdicts
    for k, (a, b) in enumerate(zip(old, new)):
        same = a[0] == b[0] and a[1] == b[1]
        opposite = (a[3] - a[2]) * (b[3] - b[2]) < 0
        verdicts.append((f"change {k + 1}: both slots together", same and opposite))
        verdicts.append((f"change {k + 1}: {RAMP_FRAMES} frames", a[1] == RAMP_FRAMES))
        verdicts.append(
            (f"change {k + 1}: linear, one rate", linear(gains[0], a) and linear(gains[1], b))
        )
    for slot in (1, 2, 3):
        verdicts.append(
            (
                f"slot {slot} reads one source frame per frame before the first change",
                idle_until_switch(steps[slot], on, old[0][0] - 16),
            )
        )
    return verdicts


def check_pan(rows: str) -> list[tuple[str, bool]]:
    """The verdicts of the Unison 1 run: the own zone's voice takes `(strong, weak)`, its
    neighbour `(weak, strong)`, so word `+0x08` is the first word of the pair."""
    left = series(rows, GAIN_PC, GAIN_LEFT)
    right = series(rows, GAIN_PC, GAIN_RIGHT)
    held = [
        (word_f32(a[-1]), word_f32(b[-1])) for a, b in zip(left, right) if a and b and a[-1] | b[-1]
    ]
    return [
        ("two voices sound", len(held) == 2),
        (
            "word +0x08 is the first of the pan pair",
            len(held) == 2 and held[0][0] > held[0][1] and held[1][0] < held[1][1],
        ),
    ]


def trace(
    binary: Path, lle_dir: Path, case: dict, program: bytes, events: list[str]
) -> str:  # pragma: no cover - needs the firmware
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / Path(case["program"]).name
        path.write_bytes(program)
        image = spc.image_dir(lle_dir, Path(tmp) / "img", path)
        rows = Path(tmp) / "rows"
        cmd = [str(binary), "--dir", str(image), "--ticks", str(TICKS_END), "--runs", "1"]
        cmd += ["--keep-boot-ports", "--volume", "127", "--sample", case["sample"]]
        cmd += ["--trace-sy-store", f"{BASE:#x}:{SLOTS * STRIDE}"]
        cmd += ["--trace-sy-store-rows", str(rows), *events, *lle_tiers.flags()]
        subprocess.run(cmd, capture_output=True, text=True, timeout=900, check=True)
        return rows.read_text()


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the firmware
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("cases", type=Path)
    ap.add_argument("lle_dir", type=Path)
    ap.add_argument("--slug", required=True)
    ap.add_argument("--binary", type=Path, default=Path("target/release/lle_engine_run"))
    ns = ap.parse_args(argv)
    cases = [json.loads(line) for line in ns.cases.read_text().splitlines() if line]
    case = next(c for c in cases if c["slug"] == ns.slug)
    base = Path(case["program"]).read_bytes()

    def run(program: bytes, events: list[str]) -> str:
        return trace(ns.binary, ns.lle_dir, case, program, events)

    legato = run(
        sfc.patch(base, legato=1),
        ["--note-on", f"{TICKS_A}:48:100", "--note-on", f"{TICKS_B}:60:100"]
        + ["--note-off", f"{TICKS_OFF}:60"],
    )
    unison = run(sfc.patch(base, unison=1), ["--note-on", f"{TICKS_A}:48:100"])
    verdicts = check_switch(legato) + check_pan(unison)
    for name, ok in verdicts:
        print(f"{'ok ' if ok else 'NOT'} {name}")
    failed = sum(not ok for _, ok in verdicts)
    print(f"{failed} of {len(verdicts)} lines not as expected")
    return int(failed > 0)


if __name__ == "__main__":  # pragma: no cover
    raise SystemExit(main())
