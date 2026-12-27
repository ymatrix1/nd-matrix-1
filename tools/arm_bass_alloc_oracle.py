#!/usr/bin/env python3
"""Compare the B3 Bass allocator model with the ARM's note-on and note-off, write for write.

On the booted ARM harness (`arm_bass_real_capture.py`) sends random or fixed sequences of MIDI
keys and checks every PNO write and the 20 voice records against `organ_bass_alloc.Bass`. The
periodic tonewheel leakage routine `0xC00BD9E0` is patched to return at once: it is not part of
the key routines. With `--leak` it runs, and its writes are compared too, in the order the ARM
calls it (each call is one item); `--mode 0|1|2` sets Tonewheel Mode.

    uv run --with unicorn --with capstone python tools/arm_bass_alloc_oracle.py \
        target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin KEYDOWN.snap --seeds 1 2
    ... --golden     # the fixed script of the Rust test: event ticks and the FNV of the writes
    ... --drawbars   # held keys, then the real 16' / 8' drawbar edits: the 126 words of a rewrite

The addresses are OS v1.66. The snapshot path is a local cache of the booted harness (created
when missing, never committed). Research: `docs/research/organ-bass-allocator.md` s4.
"""

from __future__ import annotations

import argparse
import copy
import math
import random
import struct
import sys
from collections.abc import Sequence
from pathlib import Path

import organ_bass_alloc as oa

LEAKAGE = 0xC00BD9E0
BX_LR = 0xE12FFF1E
TICK_WORD = 0x80001DC0
POOL_WORD = 0xC0599950 + 0x38
# the firmware's idle burst, not caused by keys
IDLE_WORDS = (0xB2F25, 0xB2F26, 0xB2FA1)
GAPS = (10, 11, 20, 40, 60, 120, 300)
HELD_MAX = 5
FNV_OFFSET, FNV_PRIME = 0xCBF29CE484222325, 0x100000001B3

# The script of the Rust golden: `(down, key, ticks of the harness to run after it)`. It chains
# releases of voices that have not started, reuse of own voices and stealing (four keys held).
SCRIPT: tuple[tuple[bool, int, int], ...] = (
    (True, 36, 40),
    (True, 48, 20),
    (True, 60, 10),
    (False, 48, 11),
    (True, 48, 120),
    (True, 64, 10),
    (True, 67, 10),
    (False, 36, 40),
    (True, 72, 300),
    (False, 72, 10),
    (True, 72, 10),
    (False, 72, 10),
    (False, 60, 60),
    (False, 48, 20),
    (False, 64, 20),
    (False, 67, 300),
    (True, 24, 40),
    (True, 108, 40),
    (False, 24, 120),
    (False, 108, 120),
)


# Gap of the golden script with the leakage on: longer than the routine's 240 tick period, so
# every event is followed by its own two runs.
LEAK_GOLDEN_GAP = 300


def golden_events(leak: bool) -> list[tuple[bool, int, int]]:
    """The golden script; with `leak` every gap is `LEAK_GOLDEN_GAP`."""
    return [(down, key, LEAK_GOLDEN_GAP if leak else gap) for down, key, gap in SCRIPT]


def fnv1a(data: bytes) -> int:
    h = FNV_OFFSET
    for byte in data:
        h = ((h ^ byte) * FNV_PRIME) & 0xFFFFFFFFFFFFFFFF
    return h


def stream_hash(writes: Sequence[tuple[int, int]]) -> int:
    """FNV-1a of the `(address, word)` writes, both little endian 32 bit."""
    return fnv1a(b"".join(struct.pack("<II", a, w) for a, w in writes))


def script(seed: int, length: int, span: tuple[int, int]) -> list[tuple[bool, int, int]]:
    """Random `(down, key, gap)` events with at most `HELD_MAX + 1` keys held."""
    rng = random.Random(seed)
    held: list[int] = []
    out: list[tuple[bool, int, int]] = []
    while len(out) < length:
        if held and (len(held) > HELD_MAX or rng.random() < 0.45):
            down, key = False, held.pop(rng.randrange(len(held)))
        else:
            down, key = True, rng.randint(*span)
            if key in held:
                continue
            held.append(key)
        out.append((down, key, rng.choice(GAPS)))
    return out


def model_state(model: oa.Bass) -> list[tuple]:
    return [(v.owner, v.alloc, v.start, v.end, v.releasing, v.live) for v in model.voices]


# the two item objects of the routine, by their second send argument
ITEM_OF_ARG = {2: 0, 3: 1}
MODE_FIELD = 0x1C
PERIOD = 240  # ticks of 24 kHz between leakage runs


def period_report(ticks: Sequence[int]) -> str:
    """What the leakage run ticks say about the 10 ms period. Raises when a gap is not a whole
    number of periods; a short run that cannot pin the period only says so."""
    moments = sorted(set(ticks))
    if len(moments) < 2:
        return f"leakage runs at {len(moments)} distinct tick(s): too few to check the period"
    gap = math.gcd(*(b - a for a, b in zip(moments, moments[1:], strict=False)))
    if gap % PERIOD:
        raise SystemExit(f"leakage run gaps have divisor {gap}, not a multiple of {PERIOD} ticks")
    pinned = "" if gap == PERIOD else f" (a multiple of {PERIOD}: too few to pin it)"
    return f"leakage runs at {len(moments)} distinct ticks, gap divisor {gap} ticks{pinned}"


def drawbar_moves(start: tuple[int, int], steps) -> list[tuple[tuple[int, int], int, int, bool]]:
    """`(pair, edit code, position, moved)` of every drawbar edit from the `start` positions."""
    held, out = list(start), []
    for pair in steps:
        for side, (edit, value) in enumerate(zip(EDITS, pair, strict=True)):
            out.append((pair, edit, value, held[side] != value))
            held[side] = value
    return out


def merge_leak(
    stream: Sequence[tuple[int, int]],
    calls: Sequence[tuple[int, int, int]],
    event: int,
    leak,
    keys,
) -> list[tuple[int, int]]:
    """Expected writes of a gap: `keys()` (the event's) with `leak(item)` runs around them.

    `calls` are the ARM's runs `(tick, writes of the gap before it, item)`. A run with no write
    before it and not after the `event` tick precedes the event.
    """
    early = [c for c in calls if c[1] == 0 and c[0] <= event]
    out: list[tuple[int, int]] = []
    for _tick, _n, item in early:
        out += leak(item)
    out += keys()
    for _tick, _n, item in calls[len(early) :]:
        out += leak(item)
    return out


class Arm:  # pragma: no cover - needs the firmware
    """The Bass object of the booted harness, held keys kept between events."""

    def __init__(self, code: Path, sram: Path, cache: Path, mode: int | None = None) -> None:
        import arm_bass_real_capture as rc

        self.capture = rc.Capture(code, sram, cache)
        self.emu = self.capture.bass.emu
        self.mode = mode  # None: the leakage routine is off
        self.calls: list[tuple[int, int, int]] = []
        self.seen = 0
        self.run_ticks: list[int] = []  # every leakage run since `reset`
        if mode is not None:
            from unicorn import UC_HOOK_CODE

            self.emu.uc.hook_add(UC_HOOK_CODE, self.on_leak, begin=LEAKAGE, end=LEAKAGE)

    def on_leak(self, uc, _address, _size, _data) -> None:
        from unicorn.arm_const import UC_ARM_REG_R0

        obj = uc.reg_read(UC_ARM_REG_R0)
        uc.mem_write(obj + MODE_FIELD, struct.pack("<I", self.mode))
        item = ITEM_OF_ARG[self.word(obj + 4)]
        pending = sum(
            1 for m in self.emu.messages if m.chip == "PNO" and m.dm_word not in IDLE_WORDS
        )
        self.calls.append((self.word(TICK_WORD), self.seen + pending, item))
        self.run_ticks.append(self.word(TICK_WORD))

    def reset(self, pair: tuple[int, int]) -> None:
        self.capture.arm(pair)
        setup = self.capture.bass.h.setup
        setup.freeze()
        setup.reset()
        if self.mode is None:
            self.emu.uc.mem_write(LEAKAGE, struct.pack("<I", BX_LR))
        self.emu.uc.ctl_remove_cache(LEAKAGE, LEAKAGE + 0x250)
        self.calls, self.seen, self.run_ticks = [], 0, []

    def word(self, address: int) -> int:
        return self.emu.read32(address)

    def byte(self, address: int) -> int:
        return self.emu.uc.mem_read(address, 1)[0]

    def voices(self) -> list[tuple]:
        """The 20 voice records in the form of `model_state`."""
        array = self.word(self.word(POOL_WORD))
        out = []
        for i in range(20):
            v = self.word(array + 4 * i)
            alloc, start, end = (self.word(v + o) for o in (8, 0x10, 0x18))
            if alloc == 0 and start == 0:
                out.append((None, 0, 0, 0, False, False))
                continue
            owner = (0 if self.word(v + 0x28) == 2 else 1, self.word(v + 0x34), self.word(v + 0x38))
            out.append((owner, alloc, start, end, self.word(v + 4) == 1, self.byte(v + 0x30) != 0))
        return out

    def send(self, down: bool, key: int, gap: int) -> list[tuple[int, int]]:
        import arm_keydown as kd

        self.capture.bass.h.setup.rig.send(kd.note_on(key, 100) if down else kd.note_off(key))
        return self.drain(gap)

    def drain(self, ticks: int) -> list[tuple[int, int]]:
        """The PNO writes of the next `ticks`; `calls` then holds the leakage runs among them."""
        rig = self.capture.bass.h.setup.rig
        out: list[tuple[int, int]] = []
        self.calls, self.seen = [], 0
        for _ in range(ticks):
            out += [
                (m.dm_word, m.word2)
                for _t, m in rig.tick(1)
                if m.chip == "PNO" and m.dm_word not in IDLE_WORDS
            ]
            self.seen = len(out)
        return out


def event_tick(before: list[tuple], after: list[tuple], guess: int, model, down, key) -> int:
    """Tick the ARM processed an event at: the allocation time of a voice it took, else the first
    of the next ticks at which the model reaches the same records."""
    taken = [a[1] for a, b in zip(after, before, strict=True) if a[1] != b[1]]
    if taken:
        return taken[0]
    for tick in range(guess + 1, guess + 8):
        trial = copy.deepcopy(model)
        (trial.key_on if down else trial.key_off)(key, tick)
        if model_state(trial) == after:
            return tick
    return guess + 1


def run(arm: Arm, tables, keys, levels, events, pair) -> tuple[list, list]:  # pragma: no cover
    """Replay `events` on ARM and model; returns ARM ticks and writes, raises on a difference."""
    arm.reset(pair)
    model = oa.Bass(tables, keys, levels(*pair))
    if arm.mode is not None:
        model.mode = arm.mode
    ticks, stream = [], []
    for step, (down, key, gap) in enumerate(events):
        guess, before = arm.word(TICK_WORD), arm.voices()
        got = arm.send(down, key, gap)
        after = arm.voices()
        tick = event_tick(before, after, guess, model, down, key)
        play = model.key_on if down else model.key_off
        want = merge_leak(got, arm.calls, tick, model.leak, lambda: play(key, tick))
        if want != got or model_state(model) != after:
            first = next((i for i, (g, w) in enumerate(zip(got, want)) if g != w), None)
            raise SystemExit(
                f"difference at event {step} ({'on' if down else 'off'} {key}): "
                f"{len(got)} ARM writes, {len(want)} model writes, first differing {first}"
            )
        ticks.append(tick)
        stream += got
    return ticks, stream


# `(16', 8')` positions of the drawbar check, each set by the two real edits.
DRAWBAR_STEPS = ((5, 3), (0, 8), (8, 8))
EDITS = (0x16D, 0x16E)
REWRITE_WORDS = sum(oa.WINDOW_WORDS) + 2


def run_drawbars(arm: Arm, tables, keys, levels) -> tuple[int, int, list]:  # pragma: no cover
    """Holds three keys, edits the drawbars and compares each rewrite with the model.

    Returns the edits compared, the edits that leave a position as it is (no write) and the
    ARM writes of the rewrites (the golden of the Rust test)."""
    arm.reset((8, 8))
    model = oa.Bass(tables, keys, levels(8, 8))
    if arm.mode is not None:
        model.mode = arm.mode

    def key(down: bool, k: int) -> None:
        guess, before = arm.word(TICK_WORD), arm.voices()
        got = arm.send(down, k, 300)
        tick = event_tick(before, arm.voices(), guess, model, down, k)
        play = model.key_on if down else model.key_off
        if merge_leak(got, arm.calls, tick, model.leak, lambda: play(k, tick)) != got:
            raise SystemExit(f"difference at key {'on' if down else 'off'} {k}")

    for k in (36, 48, 67):
        key(True, k)
    compared = unmoved = 0
    rewrites: list[tuple[int, int]] = []
    for pair, edit, value, moved in drawbar_moves((8, 8), DRAWBAR_STEPS):
        arm.capture.bass.edit(edit, value)
        got = arm.drain(1500)
        if not moved and not got:
            unmoved += 1
        else:
            want = model.set_levels(arm.capture.bass.levels())
            for _tick, _n, item in arm.calls:
                want += model.leak(item)
            if not got or got[-len(want) :] != want:
                raise SystemExit(f"difference in the rewrite for drawbars {pair}")
            compared += 1
            if moved:  # the Rust port sends nothing for an unchanged position
                rewrites += got[-len(want) :]
        if edit == EDITS[-1]:
            if arm.capture.bass.levels() != levels(*pair):
                raise SystemExit(f"the ARM did not reach the levels of {pair}")
            key(False, 48)
            key(True, 48)
    return compared, unmoved, rewrites


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("code", type=Path)
    p.add_argument("sram", type=Path)
    p.add_argument("cache", type=Path)
    p.add_argument("--seeds", type=int, nargs="*", default=[])
    p.add_argument("--events", type=int, default=220)
    p.add_argument("--low", type=int, default=24)
    p.add_argument("--high", type=int, default=108)
    p.add_argument("--sixteen", type=int, default=8)
    p.add_argument("--eight", type=int, default=8)
    p.add_argument("--golden", action="store_true")
    p.add_argument("--drawbars", action="store_true")
    p.add_argument("--leak", action="store_true", help="run and compare the leakage routine")
    p.add_argument("--mode", type=int, choices=(0, 1, 2), default=1, help="Tonewheel Mode")
    return p


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI
    a = build_parser().parse_args(argv)
    data = Path(__file__).resolve().parent.parent / "docs" / "research" / "data"
    tables = oa.Tables.read(a.code.read_bytes())
    keys = oa.read_keys(data / "bass-real-keys.csv", tables.taper)
    levels = oa.levels
    arm = Arm(a.code, a.sram, a.cache, a.mode if a.leak else None)
    pair = (a.sixteen, a.eight)
    for seed in a.seeds:
        events = script(seed, a.events, (a.low, a.high))
        _ticks, stream = run(arm, tables, keys, levels, events, pair)
        print(f"seed {seed} drawbars {pair}: {len(events)} events, {len(stream)} writes equal")
        if a.leak and a.mode:
            print(period_report(arm.run_ticks))
    if a.drawbars:
        compared, unmoved, rewrites = run_drawbars(arm, tables, keys, levels)
        print(
            f"{compared} drawbar rewrites under held keys equal; "
            f"{unmoved} edit(s) kept the position and wrote nothing"
        )
        print(f"rewrites: {len(rewrites)} writes, fnv1a64 {stream_hash(rewrites):#018x}")
    if a.golden:
        ticks, stream = run(arm, tables, keys, levels, golden_events(a.leak), (8, 8))
        print(f"golden: {len(stream)} writes, fnv1a64 {stream_hash(stream):#018x}")
        print(f"ticks after the first event: {[t - ticks[0] for t in ticks]}")
        if a.leak and a.mode:
            runs = sorted(set(arm.run_ticks))
            print(f"leakage runs after the first one: {[t - runs[0] for t in runs]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
