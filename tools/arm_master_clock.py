#!/usr/bin/env python3
"""The external MIDI clock estimator and the `Soft` keyboard sync of the booted ARM (OS v1.66).

Boots the firmware, finds the two clock objects by their vtables and runs their handlers:

- the external clock handler `0xC023D914` with chosen clock intervals (in ticks of the 24 kHz
  counter), and compares the average it keeps with `Estimator`, the model of `midi_clock/fw.rs`;
- the last key up hook `0xC023B3DC` and the first key down hook `0xC023CB40` with chosen clock
  positions and compares the restart with `restarts`, the model of `engine/clock_sync.rs`.

Only numbers are printed.

    uv run --with unicorn --with capstone --with pillow python -I tools/arm_master_clock.py \
        CODE SRAM

See `docs/research/master-clock-fw.md`.
"""

from __future__ import annotations

import argparse
import random
import struct
import sys
from dataclasses import dataclass, field
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))

TICKS64 = 0x80001DC0  # the 64 bit tick counter the clock handler reads
EVENT = 0x80020000  # scratch for the event; its timestamp is at +0x10
CLOCK_VPTR = 0xC044547C  # external clock object; its slot +4 is the handler
CLOCK_HANDLER = 0xC023D914
AVERAGE = 0x70  # double: mean clock interval in ticks
FLAGS = (0x58, 0x5A)  # both set: an external clock drives the Master Clock
SYNC_VPTR = 0xC04453C4  # keyboard sync object
SYNC_SUB = 0xD0  # offset of the base that carries the two key hooks
KEY_UP = 0xC023B3DC
KEY_DOWN = 0xC023CB40
MODE, CLOCK_REF, POSITION_REF, POSITION = 0x100, 0xD8, 0xE8, 0x1C
BEAT = 0x80000  # position units of one beat
OFF, SOFT, HARD = 0, 1, 2
# (position at the last key up, position at the next key down)
POSITIONS = (
    (0x100000, 0x100000),
    (0x100000, 0x100000 + BEAT - 1),
    (0x100000, 0x100000 + BEAT),
    (0x100000, 0x100000 + 9 * BEAT),
    (0x100000, 0x100000 - BEAT + 1),
    (0x100000, 0x100000 - BEAT),
    (0xF80000, 0x10),
    (0xFFFFF0, 0x10),
)


@dataclass
class Estimator:
    """The interval average of the handler, state as after boot."""

    average: float = 500.0
    ring: list[int] = field(default_factory=lambda: [0, 150, 2500])
    at: int = 0
    window: tuple[int, int] = (0, 0)
    steady: int = 0
    first: int = 0

    def tick(self, ticks: int) -> float:
        """One clock `ticks` after the previous one; the average after it."""
        if not 151 <= ticks <= 2499:
            return self.average
        self.ring[self.at] = ticks
        self.at = (self.at + 1) % 3
        outlier = ticks > self.average * 1.1 or ticks < self.average * 0.91
        used = sorted(self.ring)[1] if outlier else ticks
        self.average = used * 0.04 + self.average * 0.96
        low, high = self.window
        if low < ticks < high and self.steady < 8:
            if self.steady == 0:
                self.first = ticks
            self.steady += 1
            if self.steady == 8 and (
                int(self.first * 0.95) > self.average or int(self.first * 1.05) < self.average
            ):
                self.average = float(self.first)
        else:
            self.steady = 0
        self.window = (int(ticks * 0.9), int(ticks * 1.1))
        return self.average


def intervals(seed: int = 1, runs: int = 60) -> list[int]:
    """Steady runs with jitter, jumps, single outliers and out of range gaps."""
    rng = random.Random(seed)
    out = [500] * 12 + [600] * 6 + [1000, 500, 500] + [520] * 10 + [100, 3000, 500]
    for _ in range(runs):
        base = rng.randint(152, 2400)
        out += [base + rng.randint(-3, 3) for _ in range(rng.randint(1, 20))]
        if rng.random() < 0.5:
            out.append(rng.randint(1, 4000))
    return out


def restarts(mode: int, up: int, down: int, external: bool = False) -> bool:
    """Whether the first key down restarts the clock."""
    if external or mode == OFF:
        return False
    return mode == HARD or abs(down - up) >= BEAT


def find_object(emu, vptr: int) -> int:  # noqa: ANN001  # pragma: no cover - booted firmware
    """Address of the one object in RAM outside the code image that starts with `vptr`."""
    needle = struct.pack("<I", vptr)
    found = []
    for low, high, _perms in emu.uc.mem_regions():
        blob = emu.read_bytes(low, high - low + 1)
        at = blob.find(needle)
        while at >= 0:
            address = low + at
            if address % 4 == 0 and not 0xC0000000 <= address < 0xC0480000:
                found.append(address)
            at = blob.find(needle, at + 1)
    if len(found) != 1:
        raise RuntimeError(f"vtable {vptr:#x}: {len(found)} objects (OS v1.66 only)")
    return found[0]


def check_external(emu, clock: int) -> int:  # noqa: ANN001  # pragma: no cover - booted firmware
    """Feeds `intervals` to the handler; the number of clocks where the model differs."""
    model, now, failed = Estimator(), 1_000_000, 0
    sequence = [None, *intervals()]  # the first clock only sets the timestamp
    for step, ticks in enumerate(sequence):
        now += ticks or 1_000_000
        emu.write_bytes(TICKS64, struct.pack("<Q", now))
        emu.write_bytes(EVENT + 0x10, struct.pack("<Q", now))
        emu.call(CLOCK_HANDLER, clock, EVENT)
        got = struct.unpack("<d", emu.read_bytes(clock + AVERAGE, 8))[0]
        want = model.average if ticks is None else model.tick(ticks)
        if abs(got - want) > 1e-9:
            failed += 1
            print(f"clock {step}: interval {ticks}: ARM {got}, model {want}")
    print(f"external clock: {len(sequence)} clocks, {failed} differ")
    return failed


def check_sync(emu, sync: int) -> int:  # noqa: ANN001  # pragma: no cover - booted firmware
    position = emu.read32(sync + POSITION_REF) + POSITION
    clock = emu.read32(sync + CLOCK_REF)
    failed = cases = 0
    for flags in ((0, 0), (1, 1), (0, 1), (1, 0)):
        for mode in (OFF, SOFT, HARD):
            for up, down in POSITIONS:
                emu.write32(sync + MODE, mode)
                for offset, value in zip(FLAGS, flags, strict=True):
                    emu.write_bytes(clock + offset, bytes([value]))
                emu.write32(position, up)
                emu.call(KEY_UP, sync + SYNC_SUB)
                emu.write32(position, down)
                emu.call(KEY_DOWN, sync + SYNC_SUB)
                got = emu.read32(position) == 0
                want = restarts(mode, up, down, external=flags == (1, 1))
                cases += 1
                if got != want:
                    failed += 1
                    print(f"flags {flags} mode {mode} {up:#x} -> {down:#x}: ARM {got}")
    print(f"keyboard sync: {cases} cases, {failed} differ")
    return failed


def run(ns) -> int:  # pragma: no cover - needs the booted firmware
    import arm_screens as sc

    session = sc.Session(ns.code, ns.sram)
    session.boot()
    session.run(600)
    emu = session.emu
    clock, sync = find_object(emu, CLOCK_VPTR), find_object(emu, SYNC_VPTR)
    # the sync check first: the clock handler sets the external clock flags
    failed = check_sync(emu, sync)
    emu.write_bytes(clock + FLAGS[0], b"\0")
    emu.write_bytes(clock + FLAGS[1], b"\0")
    failed += check_external(emu, clock)
    return 1 if failed else 0


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("code", type=Path)
    ap.add_argument("sram", type=Path)
    return run(ap.parse_args(argv))


if __name__ == "__main__":  # pragma: no cover
    raise SystemExit(main())
