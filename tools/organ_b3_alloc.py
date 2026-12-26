"""The B3 key-down and key-up as the ARM does them: the drawbar item and the percussion item.

Model of `0xC00BF890` (key-down), `0xC00BF610` (key-up), `0xC00BEA08` (one partial), `0xC00BAAE4`
(output gain) and `0xC00AFC18` (percussion trigger) for organ model 0. It shares the voice pool
with the Bass model (`organ_bass_alloc`). Checked write for write against an ARM run by
`arm_b3_alloc_oracle.py`. Research: `docs/research/organ-b3-voice-alloc.md`.

All constant tables come from the user's own OS update file (D128); none is stored here.
"""

from __future__ import annotations

import struct
from dataclasses import dataclass, field

import organ_bass_alloc as oa

# v1.66 byte offsets in bank0_CODE (address - 0xC0000000): literal pools of `0xC00BF890` and
# `0xC00BAAE4`, research s2
ORDER = 0x2B0EE8  # 17 rows x 9 words: the order of the drawbar item's partials on a key-down
PERC_SHIFT = 0x2AFF88  # 15 words
PERC_BASE = 0x2AFFC4  # 15 words
PERC_TAPER = 0x27BC7C  # 128 keys x 2 harmonics, one u32 each (low byte used)

FIRST_WHEEL = 24  # window word 0 of both items
TOP_WHEEL = 102
WORDS = 80  # words of window 1 and window 2
ITEMS = 2  # 0 = drawbars, 1 = percussion
PERC_SEGMENTS = 15
PERC_CLIP = PERC_SEGMENTS << 21
PERC_CLIPPED = 0x75FE00
PERC_DELAY = 100  # ticks added to every contact delay of the percussion item
TRIGGER_LEVEL = 1 << 16
TRIGGER_BUS = 0xB45B6
GATE = 0xB44C2
GATE_RELEASED = 0x34000000
TRIGGER = ("trigger",)
NO_OWNER = (-1, -1, -1)  # matches no voice: the trigger never reuses its own


def fold(wheel: int) -> int:
    """A percussion wheel folded by octaves into the generator range."""
    while wheel < FIRST_WHEEL:
        wheel += 12
    while wheel > TOP_WHEEL:
        wheel -= 12
    return wheel


@dataclass
class B3Tables:
    """The tables the B3 adds to the Bass ones."""

    order: list[list[int]]
    perc_shift: list[int]
    perc_base: list[int]
    perc_taper: list[list[int]]  # key -> [2nd, 3rd]

    @classmethod
    def read(cls, code: bytes) -> B3Tables:
        def words(at: int, n: int, fmt: str = "I") -> list[int]:
            return list(struct.unpack_from(f"<{n}{fmt}", code, at))

        return cls(
            order=[words(ORDER + 36 * r, oa.ITEM_PARTIALS) for r in range(oa.CONTACT_ROWS)],
            perc_shift=words(PERC_SHIFT, PERC_SEGMENTS, "i"),
            perc_base=words(PERC_BASE, PERC_SEGMENTS),
            perc_taper=[
                [code[PERC_TAPER + 8 * k], code[PERC_TAPER + 8 * k + 4]] for k in range(128)
            ],
        )

    def soft_clip(self, total: int) -> int:
        """Output gain of the percussion item from the sum of its window weights."""
        if total >= PERC_CLIP:
            return PERC_CLIPPED
        seg, frac = total >> 21, total & 0x1FFFFF
        shift = self.perc_shift[seg]
        part = frac << shift if shift > 0 else frac >> -shift
        return (self.perc_base[seg] + part) & 0xFFFFFFFF

    def percussion_partials(self, key: int) -> list[oa.Partial]:
        """The percussion item's two partials of `key`: 2nd and 3rd harmonic."""
        wheels = (fold(key), fold(key + 7))
        return [oa.Partial(1, h, wheels[h], self.perc_taper[key][h]) for h in range(2)]


@dataclass
class B3(oa.Bass):
    """ARM state of the B3 keys. `keys` holds the drawbar partials of every key; `levels` is
    `[9 drawbar levels, 2 percussion levels]`."""

    b3: B3Tables | None = None
    percussion: bool = False
    perc_held: set[int] = field(default_factory=set)

    def window(self, p: oa.Partial, level: int) -> tuple[int, int]:
        at = p.wheel - FIRST_WHEEL
        acc = self.acc[p.item]
        acc[at] = acc.get(at, 0) + level
        self.total[p.item] += level
        return oa.WINDOW[p.item] + at, oa.q23_word(acc[at])

    def gain(self, item: int) -> tuple[int, int]:
        clip = self.b3.soft_clip if item else self.tables.soft_clip
        return oa.G_WORD[item], oa.q23_word(clip(self.total[item]))

    def trigger(self, now: int) -> list[tuple[int, int]]:
        """The voice the first key of the percussion item starts (`0xC00AFC18`): the first
        finished voice, else the newest, with no contact delay."""
        i = self.pick(NO_OWNER, now)
        off, length, mask, scale, shift = self.entry(False)
        v = self.voices[i]
        v.owner, v.alloc, v.start, v.end = TRIGGER, now, now, now + length
        v.releasing, v.live = False, True
        a = oa.VOICE_A + 10 * (i >> 1) + (i & 1)
        c = oa.VOICE_C + 6 * (i >> 1) + (i & 1)
        amp = -((TRIGGER_LEVEL * self.tables.level_scale[scale]) >> 8)
        return [
            (a + 8, oa.IDLE),
            (c, mask),
            (c + 4, shift + 8),
            (a + 4, oa.q23_word(amp)),
            (a + 6, oa.RING_NOTE - 1),
            (a + 2, oa.ENVELOPE[0] - 1 + off + length),
            (oa.VOICE_B + i, -(length >> 1) & 0xFFFFFFFF),
            (c + 2, ((length >> 1) - 1) & 0xFFFFFFFF),
            (a, oa.ONE),
            (a + 8, TRIGGER_BUS),
        ]

    def drawbar_order(self) -> list[int]:
        return self.b3.order[self.calls % oa.CONTACT_ROWS]

    def key_on(self, key: int, now: int) -> list[tuple[int, int]]:
        out = self._drawbar_on(key, now)
        if self.percussion:
            out += self._percussion_on(key, now)
        return out

    def _drawbar_on(self, key: int, now: int) -> list[tuple[int, int]]:
        out: list[tuple[int, int]] = []
        if key not in self.keys or key in self.held:
            if key in self.keys:
                out.append(self.gain(0))
            self.calls += 1
            return out
        self.held.add(key)
        order, row = self.drawbar_order(), self.tables.contact[self.calls % oa.CONTACT_ROWS]
        out += self._partials_on([self.keys[key][e] for e in order], key, row, 0, now)
        out.append(self.gain(0))
        self.calls += 1
        return out

    def _percussion_on(self, key: int, now: int) -> list[tuple[int, int]]:
        out: list[tuple[int, int]] = []
        if key not in self.keys or key in self.perc_held:
            if key in self.keys:
                out.append(self.gain(1))
            self.calls += 1
            return out
        if not self.perc_held:
            out += self.trigger(now)
            out.append((GATE, 0))
        self.perc_held.add(key)
        row = self.tables.contact[self.calls % oa.CONTACT_ROWS]
        out += self._partials_on(self.b3.percussion_partials(key), key, row, PERC_DELAY, now)
        out.append(self.gain(1))
        self.calls += 1
        return out

    def _partials_on(self, partials, key, row, extra, now) -> list[tuple[int, int]]:  # noqa: ANN001
        out: list[tuple[int, int]] = []
        count = 0
        for p in partials:
            out.append(self.gen(p.wheel, 1))
            level = self.amplitude(p)
            if level:
                window = self.window(p, level)
                out += self.voice(p, key, level, extra + row[count], now)
                out.append(window)
                count += 1
        return out

    def _partials_off(self, partials, key, now) -> list[tuple[int, int]]:  # noqa: ANN001
        out: list[tuple[int, int]] = []
        count = 0
        for p in partials:
            level = self.amplitude(p)
            if level:
                window = self.window(p, -level)
                out += self.voice(p, key, -level, self.tables.release_delay[count], now)
                out.append(window)
                count += 1
            out.append(self.gen(p.wheel, -1))
        return out

    def key_off(self, key: int, now: int) -> list[tuple[int, int]]:
        out: list[tuple[int, int]] = []
        if key in self.held:
            self.held.discard(key)
            out += self._partials_off(self.keys[key], key, now)
            out.append(self.gain(0))
        if key in self.perc_held:
            self.perc_held.discard(key)
            out += self._partials_off(self.b3.percussion_partials(key), key, now)
            out.append(self.gain(1))
            if not self.perc_held:
                out.append((GATE, GATE_RELEASED))
        return out

    def set_levels(self, levels: list[list[int]]) -> list[tuple[int, int]]:
        """Writes of a drawbar or harmonic change under held keys: both windows and gains."""
        self.levels = levels
        if not self.held:
            return []
        self.acc, self.total = [{}, {}], [0, 0]
        for key in sorted(self.held):
            for p in self.keys[key]:
                self.window(p, self.amplitude(p))
        for key in sorted(self.perc_held):
            for p in self.b3.percussion_partials(key):
                self.window(p, self.amplitude(p))
        out: list[tuple[int, int]] = []
        for item in range(ITEMS if self.percussion else 1):
            acc = self.acc[item]
            out += [(oa.WINDOW[item] + at, oa.q23_word(acc.get(at, 0))) for at in range(WORDS)]
            out.append(self.gain(item))
        return out
