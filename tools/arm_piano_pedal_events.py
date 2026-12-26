#!/usr/bin/env python3
"""The pedal noise events of the ARM: which `CC64` values make which events.

The sustain handler `0xC00D468C`, in the deferred timer section, turns the pedal value into
key events (type `0x28`) for the layer handlers, whose slot `+0x10` (`0xC00BAAB4`) starts or
stops a voice of the pedal companion sound. This sends every `CC64` value over UART2 and compares
the events with `events` below (`docs/research/piano-pedal-noise-resonance.md` s3).

    python tools/arm_piano_pedal_events.py <CODE> <SRAM> --cache target/keydown.snap \
        --ns4b "<backup>.ns4b" --npno "Piano/Grand/Velvet Grand Med 6.1.npno"

Reads the local firmware only; prints derived numbers (never commit the firmware).
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

DISPATCH = 0xC00C8740  # layer event dispatch, `r2` = the event, type word first
NOISE_EVENT = 0x28
KEY_OFFSET = 0x0C
STOP_VELOCITY = 64
STEPS = 20  # values per velocity ramp


def _ramp(value: int, first: int) -> int | None:
    """Velocity 38, 36 .. 0 for the 20 values from `first`."""
    step = value - first
    return 2 * (STEPS - 1 - step) if 0 <= step < STEPS else None


def events(value: int) -> list[tuple[int, bool, int]]:
    """`(key, starts, velocity)` of the events of one pedal value, sorted by key."""
    out: list[tuple[int, bool, int]] = []
    if value == 1 or 2 <= value < 2 + STEPS:
        out += [(10, False, STOP_VELOCITY), (16, False, STOP_VELOCITY)]
    for key, first in ((14, 2), (10, 24), (16, 44), (11, 65), (13, 107)):
        velocity = _ramp(value, first)
        if velocity is not None:
            out.append((key, True, velocity))
    for key, at in ((11, 23), (13, 106)):
        if value == at:
            out.append((key, False, STOP_VELOCITY))
    return sorted(out)


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path)
    ap.add_argument("--ns4b", type=Path, required=True)
    ap.add_argument("--npno", required=True)
    ns = ap.parse_args(argv)
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import arm_keydown as kd
    import arm_piano_load as pl
    from unicorn import UC_HOOK_CODE

    rig = kd.build_rig(ns.image, ns.sram, ns.cache)
    emu = rig.emu
    npno = pl.read_npno(ns.ns4b, ns.npno, limit=1 << 25)
    pl.LibraryStub({1: pl.device_image(npno, "Library.npno")}, pl.KIND_FULL).install(emu)
    pl.load_sound(emu, pl.managers(emu)[0], 1)
    pl.select_sound(emu, 1)
    pl.install_dsp_ready(emu)
    seen: set[tuple[int, bool, int]] = set()

    def on_dispatch(*_) -> None:  # noqa: ANN002
        event = emu.reg(2)
        if emu.read32(event) == NOISE_EVENT:
            key = emu.read32(event + KEY_OFFSET)
            seen.add((key, bool(emu.reg(3)), emu.read32(emu.reg(13))))

    emu.uc.hook_add(UC_HOOK_CODE, on_dispatch, begin=DISPATCH, end=DISPATCH)
    rig.tick(2)
    failed = 0
    for value in range(128):
        seen.clear()
        rig.send(bytes([0xB0, 64, value]))
        rig.tick(60)
        got = sorted(seen)
        if got != events(value):
            failed += 1
            print(f"CC64 {value}: events {got}, law {events(value)}")
    print(f"{128 - failed}/128 values equal the law")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
