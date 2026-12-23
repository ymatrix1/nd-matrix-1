#!/usr/bin/env python3
"""Which Clav rocker is which `Edt_Pno_kEq` bit: press TIMBRE in the firmware, read LEDs and OLED.

The booted panel session of `tools/arm_screens.py` presses the TIMBRE key (`0x20,0,6`). Each reading
is labelled by the `kEq` value the step routine itself computes (not by the press count): the LED
frame buffers the SRAM refresh routine (`0x800015A8`) shows, the name the pop-up's list getter
returns and the strings the OLED widgets got. No piano is loaded, so the piano type the panel code
derives from the sound class (`0xC0180E18`: 0 acoustic, 1 class 4 = Clav, 2 Electric) is forced by
a hook on its two exits. A run goes on until every value was read and `0` came back; it fails if a
step does not add 1 modulo the type's count, or a value returns with other LEDs. The acoustic run
names the three LEDs (values 1, 2, 3 are `Soft`, `Mid`, `Bright`); the Clav run then gives the LEDs
of each value `0..=7`. Note: `docs/research/piano-timbre-gain.md` s9.

    uv run --with unicorn python tools/arm_screens.py boot target/fw_unpacked/bank0_CODE.bin \
        target/fw_unpacked/bank0_SRAM.bin --out target/oled/state.bin
    uv run --with unicorn python tools/arm_clav_rockers.py target/fw_unpacked/bank0_CODE.bin \
        target/fw_unpacked/bank0_SRAM.bin --state target/oled/state.bin \
        --out docs/research/data/clav-rocker-leds.json

OS v1.66 only. The pure helpers are tested without the firmware.
"""

from __future__ import annotations

import argparse
import json
import sys
from collections.abc import Sequence
from pathlib import Path

import arm_screens as sc

# EMPIRICAL: the matrix key that opens the `Equalizer` pop-up and steps it (`arm_screens.py sweep`
# of all panel keys with the piano type forced).
TIMBRE_KEY = (0x20, 0, 6)
# VERIFIED (disassembly, run): in the step routine, `r0` at `0xC017C5F8` is the stored `kEq` and
# `r1` at `0xC017C618` the new one, `(old + delta) mod count`.
STEP_OLD, STEP_NEW = 0xC017C5F8, 0xC017C618
# VERIFIED (disassembly): the return of the name list getter `0xC017A1A0`; `r1` is still the index
# asked for, `r0` the name.
NAME_RETURN = 0xC017A1BC
# VERIFIED (disassembly of the LED refresh, SRAM `0x80001630..0x800016F4`): the four frame buffers
# in scan order (stored to `0x60000010`, `0x14`, `0x20`, `0x24`), eight columns each, active low.
LED_BUFFERS = (
    ("10", 0x8000C0C0, 4),
    ("14", 0x8000C0E0, 1),
    ("20", 0x8000C100, 4),
    ("24", 0x8000C120, 1),
)
COLUMNS = 8
# VERIFIED (disassembly `0xC0180F54`, `0xC0180FF4`): the two ways out of the piano type routine;
# `r4 + 0xC` holds the type, which selects the name list, the step count and the LEDs.
TYPE_EXITS = (0xC0180F54, 0xC0180FF4)
TYPE_ACOUSTIC, TYPE_CLAV, TYPE_ELECTRIC = 0, 1, 2
TYPES = {"acoustic": TYPE_ACOUSTIC, "clav": TYPE_CLAV, "electric": TYPE_ELECTRIC}
# VERIFIED (disassembly `0xC017C5F8..0xC017C614`; each run checks it): values per piano type.
STEPS = {TYPE_ACOUSTIC: 4, TYPE_CLAV: 8, TYPE_ELECTRIC: 6}
# The names of the three LEDs: the acoustic values 1..=3, and the Clav rocker at the same LED.
ACOUSTIC_NAMES = ("Soft", "Mid", "Bright")
ROCKERS = ("soft", "treble", "brilliant")

Led = tuple[str, int, int]  # (buffer, column, bit)


def lit_leds(buffers: dict[str, bytes]) -> set[Led]:
    """LEDs that are on (a clear bit) in the four frame buffers."""
    out: set[Led] = set()
    for name, _, width in LED_BUFFERS:
        data = buffers[name]
        for i, byte in enumerate(data):
            for k in range(8):
                if not byte >> k & 1:
                    out.add((name, i // width, (i % width) * 8 + k))
    return out


def changing(frames: Sequence[set[Led]]) -> list[set[Led]]:
    """Each frame without the LEDs that are on in every frame."""
    common = set.intersection(*frames)
    return [f - common for f in frames]


def timbre_leds(acoustic: dict[int, set[Led]]) -> list[Led]:
    """The three LEDs of values 1, 2, 3 on an acoustic piano (`Soft`, `Mid`, `Bright`)."""
    if acoustic[0] or any(len(acoustic[v]) != 1 for v in (1, 2, 3)):
        raise ValueError(f"not one LED per acoustic value: {acoustic}")
    leds = [next(iter(acoustic[v])) for v in (1, 2, 3)]
    if len(set(leds)) != 3:
        raise ValueError(f"acoustic values share a LED: {leds}")
    return leds


def rockers_of(lit: set[Led], leds: Sequence[Led]) -> list[str]:
    """Clav rocker names of the lit LEDs, in panel order."""
    if not lit <= set(leds):
        raise ValueError(f"a LED outside the TIMBRE group changed: {sorted(lit - set(leds))}")
    return [name for name, led in zip(ROCKERS, leds, strict=True) if led in lit]


def check_steps(steps: Sequence[tuple[int, int]], count: int) -> list[int]:
    """The values `kEq` took, from `(old, new)` per step: from 0, each adds 1 modulo `count`."""
    value = 0
    for old, new in steps:
        if old != value or new != (value + 1) % count:
            raise ValueError(f"step {old} -> {new} after value {value}, modulo {count}")
        value = new
    return [0, *(new for _, new in steps)]


def by_value(readings: Sequence[tuple[int, set[Led]]], count: int) -> dict[int, set[Led]]:
    """LEDs per value; every value is read, 0 again at the end, and a repeat shows the same."""
    out: dict[int, set[Led]] = {}
    for value, lit in readings:
        if out.setdefault(value, lit) != lit:
            raise ValueError(f"value {value} shows {sorted(lit)}, before {sorted(out[value])}")
    if sorted(out) != list(range(count)) or [v for v, _ in readings].count(0) < 2:
        raise ValueError(f"not a full cycle of {count}: {[v for v, _ in readings]}")
    return out


def run_type(code: Path, sram: Path, state: Path, piano_type: int):  # noqa: ANN201  # pragma: no cover
    """Press TIMBRE through a full cycle: LEDs, `kEq` sequence, getter names and drawn strings."""
    session = sc.Session(code, sram)
    session.load_state(state.read_bytes())
    emu = session.emu
    count = STEPS[piano_type]
    old: list[int] = []
    steps: list[tuple[int, int]] = []
    names: dict[int, str] = {}

    def force(_uc, _address, _size, _user) -> None:  # noqa: ANN001
        emu.write32(emu.reg(4) + 0xC, piano_type)

    def on_old(_uc, _address, _size, _user) -> None:  # noqa: ANN001
        old.append(emu.reg(0))

    def on_new(_uc, _address, _size, _user) -> None:  # noqa: ANN001
        steps.append((old[-1], emu.reg(1)))

    def on_name(_uc, _address, _size, _user) -> None:  # noqa: ANN001
        raw = emu.read_bytes(emu.reg(0), 32).split(b"\0")[0]
        names[emu.reg(1)] = raw.decode("latin-1")

    hooks = [(a, force) for a in TYPE_EXITS]
    hooks += [(STEP_OLD, on_old), (STEP_NEW, on_new), (NAME_RETURN, on_name)]
    for address, hook in hooks:
        emu.uc.hook_add(emu._u.UC_HOOK_CODE, hook, begin=address, end=address)  # noqa: SLF001

    def leds() -> set[Led]:
        lit: set[Led] = set()
        for _ in range(3):  # several times: the panel may blink a LED
            session.run(7)
            lit |= lit_leds({n: emu.read_bytes(a, COLUMNS * width) for n, a, width in LED_BUFFERS})
        return lit

    readings = [(0, leds())]
    texts: dict[int, list[str]] = {}
    for _ in range(3 * count):
        first = len(session.texts)  # the pop-up may redraw after the press returns
        session.press([TIMBRE_KEY])
        lit = leds()
        if not steps:
            continue
        value = steps[-1][1]
        readings.append((value, lit))
        drawn = dict.fromkeys(t.text for t in session.texts[first:] if t.text != "Equalizer")
        texts.setdefault(value, []).extend(t for t in drawn if t not in texts.get(value, []))
        seen = {v for v, _ in readings[1:]}
        if len(seen) == count and value == 0:
            break
    sequence = check_steps(steps, count)
    frames = changing([lit for _, lit in readings])
    labelled = [(v, f) for (v, _), f in zip(readings, frames, strict=True)]
    return by_value(labelled, count), sequence, names, texts


def report(runs: dict[str, tuple]) -> dict:
    """The committed JSON from `{type name: run_type result}`."""
    acoustic, clav = runs["acoustic"][0], runs["clav"][0]
    leds = timbre_leds(acoustic)
    _, _, names, texts = runs["clav"]
    return {
        "os": "1.66",
        "leds": {name: list(led) for name, led in zip(ACOUSTIC_NAMES, leds, strict=True)},
        "keq_sequence": {kind: run[1] for kind, run in runs.items()},
        "clav": [
            {
                "keq": v,
                "rockers": rockers_of(clav[v], leds),
                "popup_name": names.get(v),
                "drawn": texts.get(v, []),
            }
            for v in range(STEPS[TYPE_CLAV])
        ],
    }


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--state", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    ns = ap.parse_args(argv)
    runs = {kind: run_type(ns.image, ns.sram, ns.state, t) for kind, t in TYPES.items()}
    data = report(runs)
    ns.out.write_text(json.dumps(data, indent=1) + "\n", encoding="utf-8")
    print(data["keq_sequence"])
    for row in data["clav"]:
        print(row)
    return 0


if __name__ == "__main__":
    sys.exit(main())
