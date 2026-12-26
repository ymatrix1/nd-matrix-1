#!/usr/bin/env python3
"""The Master Clock tap key of the booted ARM (OS v1.66): how taps become a tempo.

Boots the firmware with the panel models, taps the MASTER CLOCK key `(0x01, 0, 0)` at chosen
times of the 24 kHz tick counter and reads the tempo text the screen draws. Four taps make a
tempo: the mean of the last four intervals (three on the fourth tap), at most 240 BPM. The 30 BPM floor is the range of the
tempo parameter; a slow series is drawn too late by this harness to be checked here.
Only numbers are printed.

    uv run --with unicorn python -I tools/arm_tap_tempo.py CODE SRAM

See `docs/research/master-clock-tap.md`.
"""

from __future__ import annotations

import argparse
import re
import struct
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))

TICK_RATE = 24_000  # ARM timer interrupts per second
TICKS64 = 0x80001DC0  # the 64 bit tick counter the key handler reads
TAP_KEY = (0x01, 0, 0)
# (intervals in ticks, expected BPM)
CASES = (
    ((7200, 7200, 7200), 200),
    ((14400, 14400, 14400), 100),
    ((3600, 3600, 3600), 240),
    ((12000, 12000, 14400), 112),
    ((10000, 10000, 10000), 144),
    ((14400, 12000, 12000), 112),
    ((14400, 14400, 14400, 7200), 114),
    ((14400,) * 7 + (8000,) * 3, 150),
)
WINDOW = 4  # intervals the firmware averages


def mean_bpm(intervals: tuple[int, ...]) -> float:
    """Tempo of the mean of the last `WINDOW` intervals, clamped to the panel range."""
    intervals = intervals[-WINDOW:]
    bpm = 60 * TICK_RATE * len(intervals) / sum(intervals)
    return min(240.0, max(30.0, bpm))


def bpm_of(texts: list[str]) -> int | None:
    """The last tempo among the drawn strings (`"113 bpm"`)."""
    found = [m.group(1) for t in texts if (m := re.search(r"(\d+)\s*bpm", t))]
    return int(found[-1]) if found else None


def run(ns) -> int:  # pragma: no cover - needs the booted firmware
    import arm_screens as sc

    s = sc.Session(ns.code, ns.sram)
    s.boot()

    def port_byte(port: int) -> int:
        held = s.keys.held
        return sum(1 << b for st, p, b in held if st == s.keys.strobe and p == port)

    s.keys.port_byte = port_byte
    s.run(600)

    def tap(at: int) -> int | None:
        s.emu.uc.mem_write(TICKS64, struct.pack("<Q", at))
        before = len(s.texts)
        for press in (s.keys.press, s.keys.release):
            press(*TAP_KEY)
            s.run(300)
        return bpm_of([t.text for t in s.texts[before:]])

    at = struct.unpack("<Q", s.emu.read_bytes(TICKS64, 8))[0] + 1_000_000
    failed = 0
    for intervals, want in CASES:
        shown = [tap(at)]
        for d in intervals:
            at += d
            shown.append(tap(at))
        # the screen redraws on its own schedule: let some firmware time pass
        before = len(s.texts)
        s.emu.uc.mem_write(TICKS64, struct.pack("<Q", at + 4800))
        s.run(1500)
        late = bpm_of([t.text for t in s.texts[before:]])
        shown.append(late)
        got = next((v for v in reversed(shown) if v is not None), None)
        # the key is read on a poll, so a tap lands a few ms late: one BPM of slack
        ok = got is not None and abs(got - mean_bpm(intervals)) <= 1.0
        failed += not ok
        print(f"intervals {intervals}: shown {shown}, want {want}: {'ok' if ok else 'FAIL'}")
        at += 20 * TICK_RATE
    return 1 if failed else 0


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("code", type=Path)
    ap.add_argument("sram", type=Path)
    return run(ap.parse_args(argv))


if __name__ == "__main__":  # pragma: no cover
    raise SystemExit(main())
