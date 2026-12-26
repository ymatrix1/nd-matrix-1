#!/usr/bin/env python3
"""Model of the B3 Bass note-on / note-off of the ARM: voice allocator and release records.

The ARM (`0xC00BF890` key-down, `0xC00BF610` key-up, `0xC00BEA08` per partial) turns a Bass key
into DM writes of the PNO core 1 machine: the generator weight of the wheel, the window weight,
the output gain `G` and one **voice** per partial. A voice is a short envelope that hides the step
of the window weight: it subtracts the new weight and lets it go (attack, after a contact delay),
or adds the removed weight back and lets it decay (release). This module is that code as a pure
function of `(events, time)`; the constant tables are read from `bank0_CODE` of the user's own OS
file, nothing of the firmware is stored here (D128).

The addresses are OS v1.66. Research: `docs/research/organ-bass-allocator.md`. The oracle that
compares this model with the ARM write for write is `tools/arm_bass_alloc_oracle.py`.
"""

from __future__ import annotations

import csv
import struct
from dataclasses import dataclass, field
from pathlib import Path

# VERIFIED (listing and run, research note s2): `bank0_CODE` byte offsets (address - 0xC0000000)
# of the constant tables the two key routines read.
WHEEL_PAIRS, WHEELS = 0x27B7FC, 103  # bytes (c, b) per wheel
CONTACT, CONTACT_ROWS, ITEM_PARTIALS = 0x27B940, 17, 9  # u32 start delays, 17 rows of 9
RELEASE_DELAY = 0x2B048C  # u32 x 9
COUNT_CURVE = 0x2B04D4  # u8 x 99
SOFT_SHIFT, SOFT_BASE, SOFT_SEGMENTS = 0x2B0004, 0x2B0040, 15  # i32 / u32
ATTACK, ATTACK_ENTRIES = 0x2A82A0, 7  # u32 x 5: offset, length, byte mask, level index, shift
RELEASE, RELEASE_ENTRIES = 0x2A832C, 15
LEVEL_SCALE = 0x2A84F0  # u32 x 10
# VERIFIED (listing and run, research note s5): the tonewheel leakage matrix of `0xC00BD9E0`,
# bytes, one row of 79 destination wheels (24..102) per source wheel. Rows 24.. are the B3 one.
LEAK_MATRIX, LEAK_ROWS, LEAK_COLUMNS = 0x2B114C, 103, 79
LEAK_FIRST_DEST = 24  # the ARM global `0xC05415E4`
# VERIFIED (run, `tests::the_tapers_of_the_file_give_the_captured_weights` of
# `b3_bass_partials.rs`): the partial taper, one row of 8 u32 (low byte) per key from key 24.
TAPER, TAPER_KEYS, TAPER_PARTIALS = 0x27ECDC, 85, 8
FIRST_KEY = 24
# VERIFIED (listing and run): the curve of the drawbar positions and the float literals
# `(16' factor, 8' factor)` of the level update `0xC00BDC2C`, one pair per entry (2 then 6).
DRAWBAR_CURVE = (0, 3, 6, 13, 22, 39, 62, 87, 127)
LEVEL_FACTORS = (
    (0.55, 0.0),
    (0.7, 0.0),
    (0.35, 0.75),
    (0.28, 0.6),
    (0.0, 1.1),
    (0.0, 0.84),
    (0.0, 0.53),
    (0.0, 0.35),
)
# Tonewheel Mode: Clean, Vintage 1, Vintage 2.
CLEAN, VINTAGE1, VINTAGE2 = 0, 1, 2

# VERIFIED (run): DM addresses of the machine the routines write.
GEN_BASE = 0x9510A  # + wheel
WINDOW = (0x951F1, 0x95241)  # + wheel - item base, per item
G_WORD = (0xB44C9, 0xB44CB)
OUT_BUS = (0xB45AE, 0xB45B2)  # layer 0
IDLE = 0xB33C2
ENVELOPE = (0xB33DE, 0xB3660)  # attack, release
RING_NOTE = 0xB32E8  # + wheel
VOICE_A, VOICE_B, VOICE_C = 0x954E6, 0x9559C, 0xB4246
ITEM_BASE = (0, 12)  # first wheel of an item's window
VOICES = 20
WINDOW_WORDS = (56, 68)
ONE = 0x3F800000  # float 1.0, the ramp word of a Bass voice
CLIP, CLIPPED = 0x7800000, 0x7FC000
# VERIFIED (D130): the tick `0x80001DC0` counts at 24 kHz.
TICK_HZ = 24000
# MIDI-like wheel numbers of the tracked CSV are the ARM wheel plus this.
CSV_WHEEL = 12


def f32(value: float) -> float:
    return struct.unpack("<f", struct.pack("<f", value))[0]


def q23_word(value: int) -> int:
    """Float word of the fixed point `value / 2^23` as `0xC001FF18` sends it (truncated)."""
    if value == 0:
        return 0
    sign, mag = (0x80000000, -value) if value < 0 else (0, value)
    n = mag.bit_length()
    mant = (mag << (24 - n)) if n <= 24 else (mag >> (n - 24))
    return sign | ((126 + n - 23) << 23) | (mant & 0x7FFFFF)


@dataclass
class Tables:
    """Constant tables of `bank0_CODE`."""

    c: list[int]
    b: list[int]
    contact: list[list[int]]
    release_delay: list[int]
    curve: list[int]
    soft_shift: list[int]
    soft_base: list[int]
    attack: list[tuple[int, ...]]
    release: list[tuple[int, ...]]
    level_scale: list[int]
    leak: bytes = b""
    taper: list[list[int]] = field(default_factory=list)  # key from 24 x partial

    @classmethod
    def read(cls, code: bytes) -> Tables:
        def words(at: int, n: int, fmt: str = "I") -> list[int]:
            return list(struct.unpack_from(f"<{n}{fmt}", code, at))

        def entries(at: int, n: int) -> list[tuple[int, ...]]:
            return [tuple(words(at + 20 * i, 5)) for i in range(n)]

        return cls(
            c=list(code[WHEEL_PAIRS : WHEEL_PAIRS + 2 * WHEELS : 2]),
            b=list(code[WHEEL_PAIRS + 1 : WHEEL_PAIRS + 2 * WHEELS : 2]),
            contact=[words(CONTACT + 36 * r, ITEM_PARTIALS) for r in range(CONTACT_ROWS)],
            release_delay=words(RELEASE_DELAY, ITEM_PARTIALS),
            curve=list(code[COUNT_CURVE : COUNT_CURVE + 100]),
            soft_shift=words(SOFT_SHIFT, SOFT_SEGMENTS, "i"),
            soft_base=words(SOFT_BASE, SOFT_SEGMENTS),
            attack=entries(ATTACK, ATTACK_ENTRIES),
            release=entries(RELEASE, RELEASE_ENTRIES),
            level_scale=words(LEVEL_SCALE, 10),
            leak=bytes(code[LEAK_MATRIX : LEAK_MATRIX + LEAK_ROWS * LEAK_COLUMNS]),
            taper=[
                [w & 0xFF for w in words(TAPER + 4 * TAPER_PARTIALS * k, TAPER_PARTIALS)]
                for k in range(TAPER_KEYS)
            ],
        )

    def gen_weight(self, wheel: int, held: int) -> int:
        """Fixed point generator weight of `wheel` with `held` writes on it."""
        return (0x7F00 - self.curve[held] * self.b[wheel] + 0x80) * self.c[wheel]

    def soft_clip(self, total: int) -> int:
        """Output gain of an item from the sum of its window weights (`0xC00BAAE4`)."""
        if total >= CLIP:
            return CLIPPED
        seg, frac = total >> 23, total & 0x7FFFFF
        shift = self.soft_shift[seg]
        part = frac << shift if shift > 0 else frac >> -shift
        return (self.soft_base[seg] + part) & 0xFFFFFFFF


@dataclass
class Partial:
    """One partial of a key: item (0 = 16', 1 = 8'), its entry, ARM wheel and taper byte."""

    item: int
    entry: int
    wheel: int
    taper: int


def read_keys(keys_csv: Path, taper: list[list[int]]) -> dict[int, list[Partial]]:
    """Partials per key: positions of `keys_csv` with the taper bytes of the OS file."""
    out: dict[int, list[Partial]] = {}
    with keys_csv.open(newline="") as f:
        for row in csv.DictReader(f):
            key, entry = int(row["key"]), int(row["entry"])
            item = int(row["window"]) - 1
            wheel = int(row["wheel"]) - CSV_WHEEL
            out.setdefault(key, []).append(
                Partial(item, entry - 2 * item, wheel, taper[key - FIRST_KEY][entry])
            )
    return out


def levels(sixteen: int, eight: int) -> list[list[int]]:
    """`[levels of item 0, levels of item 1]` at the drawbar positions, each part truncated."""

    def part(position: int, factor: float) -> int:
        return int(f32(DRAWBAR_CURVE[position] * f32(factor)))

    flat = [part(sixteen, a) + part(eight, b) for a, b in LEVEL_FACTORS]
    return [flat[:2], flat[2:]]


@dataclass
class Voice:
    owner: tuple[int, int, int] | None = None  # (item, key, partial)
    alloc: int = 0
    start: int = 0
    end: int = 0
    releasing: bool = False
    live: bool = False


@dataclass
class Bass:
    """ARM state of the Bass object: voices, counters, held writes and window sums."""

    tables: Tables
    keys: dict[int, list[Partial]]
    levels: list[list[int]]
    voices: list[Voice] = field(default_factory=lambda: [Voice() for _ in range(VOICES)])
    calls: int = 0  # item key-down calls, selects the contact delay row
    used: list[int] = field(default_factory=lambda: [0, 0])  # attack / release entry counters
    held_wheel: dict[int, int] = field(default_factory=dict)
    acc: list[dict[int, int]] = field(default_factory=lambda: [{}, {}])
    total: list[int] = field(default_factory=lambda: [0, 0])
    held: set[int] = field(default_factory=set)
    mode: int = VINTAGE1
    leaked: list[dict[int, int]] = field(default_factory=lambda: [{}, {}])

    def leakage(self, item: int, wheel: int) -> int:
        """Leak of the item's sums into `wheel` (`0xC00BD9E0`)."""
        first, end = ITEM_BASE[item], ITEM_BASE[item] + WINDOW_WORDS[item]
        if self.mode == CLEAN:
            return 0
        start = first
        if self.mode == VINTAGE1 and first + 12 <= wheel:
            start = wheel - 12
        column, acc, matrix = wheel - LEAK_FIRST_DEST, self.acc[item], self.tables.leak
        total = sum(
            matrix[LEAK_COLUMNS * source + column] * acc.get(source - first, 0)
            for source in range(start, end)
        )
        return total >> (14 if self.mode == VINTAGE1 else 12)

    def leak(self, item: int) -> list[tuple[int, int]]:
        """Writes of one run of the periodic routine: the wheels whose leak changed."""
        first = ITEM_BASE[item]
        out: list[tuple[int, int]] = []
        for wheel in range(max(LEAK_FIRST_DEST, first), first + WINDOW_WORDS[item]):
            at, add = wheel - first, self.leakage(item, wheel)
            if add == self.leaked[item].get(at, 0):
                continue
            self.leaked[item][at] = add
            out.append((WINDOW[item] + at, q23_word(self.acc[item].get(at, 0) + add)))
        return out

    def amplitude(self, p: Partial) -> int:
        return ((256 * p.taper) >> 4) * self.levels[p.item][p.entry]

    def pick(self, owner: tuple[int, int, int], now: int) -> int:
        """Voice of a partial: its own, else the first finished, else the newest allocation."""
        for i, v in enumerate(self.voices):
            if v.owner == owner:
                return i
        newest = 0
        for i, v in enumerate(self.voices):
            if now < v.alloc or now > v.end:
                return i
            if v.alloc > self.voices[newest].alloc:
                newest = i
        return newest

    def entry(self, release: bool) -> tuple[int, ...]:
        table = self.tables.release if release else self.tables.attack
        n = (self.used[release] + 1) % len(table)
        self.used[release] = n
        return table[n]

    def voice(self, p: Partial, key: int, level: int, delay: int, now: int) -> list:
        """Writes of one partial's voice; `level` is negative on a release."""
        owner = (p.item, key, p.entry)
        release = level < 0
        mine = next((i for i, v in enumerate(self.voices) if v.owner == owner), None)
        if release and mine is not None:
            v = self.voices[mine]
            if v.live and not v.releasing and now < v.start:
                v.live = False
                return [(VOICE_A + 10 * (mine >> 1) + (mine & 1) + 8, IDLE)]
        i = self.pick(owner, now)
        off, length, mask, scale, shift = self.entry(release)
        half = delay >> 1
        v = self.voices[i]
        v.owner, v.alloc, v.start = owner, now, now + half
        v.end, v.releasing, v.live = now + half + length, release, True
        a = VOICE_A + 10 * (i >> 1) + (i & 1)
        c = VOICE_C + 6 * (i >> 1) + (i & 1)
        amp = -((level * self.tables.level_scale[scale]) >> 8)
        return [
            (a + 8, IDLE),
            (c, mask),
            (c + 4, shift + 8),
            (a + 6, RING_NOTE + p.wheel),
            (a + 2, ENVELOPE[release] - 1 + off + length),
            (VOICE_B + i, -(half + (length >> 1)) & 0xFFFFFFFF),
            (a + 4, q23_word(amp)),
            (c + 2, ((length >> 1) - 1) & 0xFFFFFFFF),
            (a, ONE),
            (a + 8, OUT_BUS[p.item]),
        ]

    def window(self, p: Partial, level: int) -> tuple[int, int]:
        at = p.wheel - ITEM_BASE[p.item]
        acc = self.acc[p.item]
        acc[at] = acc.get(at, 0) + level
        self.total[p.item] += level
        return WINDOW[p.item] + at, q23_word(acc[at] + self.leaked[p.item].get(at, 0))

    def gen(self, wheel: int, step: int) -> tuple[int, int]:
        n = self.held_wheel.get(wheel, 0)
        n = min(n + 1, 99) if step > 0 else max(n - 1, 0)
        self.held_wheel[wheel] = n
        return GEN_BASE + wheel, q23_word(self.tables.gen_weight(wheel, n))

    def gain(self, item: int) -> tuple[int, int]:
        return G_WORD[item], q23_word(self.tables.soft_clip(self.total[item]))

    def set_levels(self, levels: list[list[int]]) -> list[tuple[int, int]]:
        """Writes of a level change (`0xC00BDC2C`) under held keys: both windows and gains."""
        self.levels = levels
        if not self.held:
            return []
        self.acc, self.total = [{}, {}], [0, 0]
        for key in sorted(self.held):
            for p in self.keys[key]:
                self.window(p, self.amplitude(p))
        out: list[tuple[int, int]] = []
        for item, n in enumerate(WINDOW_WORDS):
            acc, leak = self.acc[item], self.leaked[item]
            out += [
                (WINDOW[item] + at, q23_word(acc.get(at, 0) + leak.get(at, 0))) for at in range(n)
            ]
            out.append(self.gain(item))
        return out

    def key_on(self, key: int, now: int) -> list[tuple[int, int]]:
        out: list[tuple[int, int]] = []
        if key not in self.keys or key in self.held:
            self.calls += 2
            return out
        self.held.add(key)
        for item in (0, 1):
            row = self.tables.contact[self.calls % CONTACT_ROWS]
            count = 0
            for p in (p for p in self.keys[key] if p.item == item):
                out.append(self.gen(p.wheel, 1))
                level = self.amplitude(p)
                if level:
                    window = self.window(p, level)
                    out += self.voice(p, key, level, row[count], now)
                    out.append(window)
                    count += 1
            out.append(self.gain(item))
            self.calls += 1
        return out

    def key_off(self, key: int, now: int) -> list[tuple[int, int]]:
        out: list[tuple[int, int]] = []
        if key not in self.held:
            return out
        self.held.discard(key)
        for item in (0, 1):
            count = 0
            for p in (p for p in self.keys[key] if p.item == item):
                level = self.amplitude(p)
                if level:
                    window = self.window(p, -level)
                    out += self.voice(p, key, -level, self.tables.release_delay[count], now)
                    out.append(window)
                    count += 1
                out.append(self.gen(p.wheel, -1))
            out.append(self.gain(item))
        return out
