#!/usr/bin/env python3
"""The table builder `0xC01BE108` (OS v1.66): its index and gain laws, modelled and checked.

The routine reads a three point curve (frequency, gain `a`, gain `b`) from a RAM object and a
three set bank of coefficient rows (`0x2f730c`), and fills six 128 entry tables that it sends to
PNO core 2 and the ORG cores. `verify` runs the ARM routine (unicorn) with chosen object values
and compares every table entry with this model, word for word.

    uv run --with unicorn python tools/arm_swept_bank_law.py verify \
        target/fw_unpacked/bank0_CODE.bin

The rows and the gain table are read from the image at run time (D20, D128). Note:
`docs/research/fx-swept-bank-law.md`.
"""

from __future__ import annotations

import argparse
import random
import struct
import sys
from pathlib import Path

#: VERIFIED (OS v1.66, `verify`): image base, routine, the address after the last table write.
BASE, ENTRY, TABLES_DONE = 0xC0000000, 0xC01BE108, 0xC01BE938
#: VERIFIED (`verify`): the row bank, 3 sets x 6 rows x 128 `f32`, and the 128 entry gain table.
BANK_ADDR, GAIN_ADDR, ROWS, STEPS = 0xC02F730C, 0xC02F970C, 6, 128
#: VERIFIED (literal words `0x42820000`, `0x409A0289` = `ln(8000 / 65)`).
F_LOW_HZ, F_LOG_SPAN = 65.0, 4.812809467315674
#: VERIFIED (`verify`): steps at which the three points sit, and the gain limits in dB.
POINT_STEPS, GAIN_DB = (40, 64, 88), 20.0
#: VERIFIED (`verify`): object field offsets per point, and the row set selector.
FREQ_AT, GAIN_A_AT, GAIN_B_AT = (0x180, 0x188, 0x190), (0x198, 0x1A0, 0x1A8), (0x1B0, 0x1B8, 0x1C0)
SELECT_AT = 0x1C8
#: VERIFIED (`verify`): `[obj + 0x1C8]` to row set; any other value takes set 1.
ROW_SET = {1: 0, 0: 1, 2: 2}
#: VERIFIED (`verify`): the RAM arrays, first entry of each, in the order of the DSP tables.
ARRAYS = (0xC05A4FAC, 0xC05A51B0, 0xC05A53B4, 0xC05A55B8, 0xC05A57BC, 0xC05A59C0)


def f32(x: float) -> float:
    """`x` rounded to single precision, as the soft float helpers round."""
    return struct.unpack("<f", struct.pack("<f", x))[0]


def bits(x: float) -> int:
    return struct.unpack("<I", struct.pack("<f", x))[0]


def log_position(freq_hz: float, ln) -> float:
    """`ln(f / 65) / ln(8000 / 65)` in single precision, `0` for `f <= 0`."""
    if not freq_hz > 0.0:
        return 0.0
    return f32(ln(f32(freq_hz / F_LOW_HZ)) / F_LOG_SPAN)


def position(step: int, points: tuple[float, float, float]) -> float:
    """Bank position of `step` for the log positions of the three points (piecewise linear)."""
    low, mid, high = points
    span = POINT_STEPS[1] - POINT_STEPS[0]
    slope = f32(f32(mid - low) / span) if step < POINT_STEPS[1] else f32(f32(high - mid) / span)
    return f32(f32(f32(step - POINT_STEPS[1]) * slope) + mid)


def gain_db(step: int, points: tuple[float, float, float]) -> float:
    """Gain in dB at `step`: held outside the outer points, linear between (double precision)."""
    low, mid, high = points
    first, centre, last = POINT_STEPS
    if step < first:
        return low
    if step > last:
        return high
    delta = f32(mid - low) if step < centre else f32(high - mid)
    return delta / (centre - first) * (step - centre) + mid


def lookup(table: tuple[float, ...], x: float) -> float:
    """Linear interpolation of a 128 entry table at `x` in `0..1`, ends held."""
    if x < 0.0:
        return table[0]
    if x > 1.0:
        return table[STEPS - 1]
    scaled = f32(x * (STEPS - 1))
    i = int(scaled)
    frac = f32(scaled - i)
    if i >= STEPS - 1:
        return table[STEPS - 1]
    return f32(f32(f32(table[i + 1] - table[i]) * frac) + table[i])


def linear_gain(db: float, table: tuple[float, ...]) -> float:
    """The gain table entry for `db`: `-20..20` dB over its 128 entries."""
    if db < -GAIN_DB:
        return table[0]
    if db > GAIN_DB:
        return table[STEPS - 1]
    return lookup(table, f32((db + GAIN_DB) / (2 * GAIN_DB)))


def short_float(x: float) -> int:
    """The 16 bit word of `x`: sign, 4 exponent bits (biased exponent - 8), 11 mantissa bits."""
    w = bits(x)
    return (w >> 31) << 15 | (((w >> 23) - 8) & 0xF) << 11 | (w & 0x7F_FFFF) >> 12


def build(freqs, gains_a, gains_b, rows, gain_table, ln) -> list[list[int]]:
    """The six tables (128 words each) for one object. `rows` are the six rows of one set."""
    points = tuple(log_position(f32(f), ln) for f in freqs)
    ga = tuple(f32(g) for g in gains_a)
    gb = tuple(f32(g) for g in gains_b)
    out: list[list[int]] = [[] for _ in range(ROWS)]
    a, b, a2, b2, c, c2 = rows
    for step in range(STEPS):
        x = position(step, points)
        g1 = linear_gain(gain_db(step, ga), gain_table)
        g2 = linear_gain(gain_db(step, gb), gain_table)
        out[0].append(short_float(g1) << 16 | short_float(g2))
        out[1].append(short_float(lookup(b, x)) << 16 | short_float(lookup(a, x)))
        out[2].append(bits(lookup(c2, x)))
        out[3].append(bits(lookup(c, x)))
        out[4].append(bits(-lookup(b2, x)))
        out[5].append(bits(-lookup(a2, x)))
    return out


def read_rows(image: bytes, row_set: int) -> list[tuple[float, ...]]:
    start = BANK_ADDR - BASE + row_set * ROWS * STEPS * 4
    return [struct.unpack_from(f"<{STEPS}f", image, start + 4 * STEPS * k) for k in range(ROWS)]


def run_arm(image: bytes, fields: dict[int, int]):  # pragma: no cover - needs unicorn
    """Runs the routine up to the last table write; returns `(tables, ln)`."""
    from unicorn import UC_ARCH_ARM, UC_MODE_ARM, Uc
    from unicorn import arm_const as arm

    obj, stack, stop = 0x1000_0000, 0x2000_F000, 0x3000_0000
    u = Uc(UC_ARCH_ARM, UC_MODE_ARM)
    u.mem_map(BASE, 0x60_0000)
    u.mem_write(BASE, image)
    for at in (obj, stack & ~0xFFFF, stop):
        u.mem_map(at, 0x1_0000)

    def ln(x: float) -> float:
        u.reg_write(arm.UC_ARM_REG_R0, bits(x))
        u.reg_write(arm.UC_ARM_REG_SP, stack)
        u.reg_write(arm.UC_ARM_REG_LR, stop)
        u.emu_start(0xC027_1EDC, stop, count=100_000)
        return struct.unpack("<f", struct.pack("<I", u.reg_read(arm.UC_ARM_REG_R0)))[0]

    for offset, word in fields.items():
        u.mem_write(obj + offset, struct.pack("<I", word))
    u.reg_write(arm.UC_ARM_REG_R0, obj)
    u.reg_write(arm.UC_ARM_REG_SP, stack)
    u.emu_start(ENTRY, TABLES_DONE, count=50_000_000)
    if u.reg_read(arm.UC_ARM_REG_PC) != TABLES_DONE:
        raise RuntimeError("the routine did not reach the end of its table loop")
    tables = [list(struct.unpack(f"<{STEPS}I", u.mem_read(a, 4 * STEPS))) for a in ARRAYS]
    return tables, ln


def random_case(rng: random.Random):
    freqs = [rng.choice([0.0, rng.uniform(20.0, 12_000.0)]) for _ in range(3)]
    gains = [[rng.uniform(-26.0, 26.0) for _ in range(3)] for _ in range(2)]
    return freqs, gains[0], gains[1], rng.choice([0, 1, 2])


def verify(image: bytes, cases: int, seed: int) -> tuple[int, int]:  # pragma: no cover
    """`(words compared, words that differ)` over `cases` random objects."""
    rng = random.Random(seed)
    gain_table = struct.unpack_from(f"<{STEPS}f", image, GAIN_ADDR - BASE)
    total = bad = 0
    for _ in range(cases):
        freqs, ga, gb, select = random_case(rng)
        fields = {SELECT_AT: select}
        for offsets, values in ((FREQ_AT, freqs), (GAIN_A_AT, ga), (GAIN_B_AT, gb)):
            fields.update({o: bits(v) for o, v in zip(offsets, values, strict=True)})
        got, ln = run_arm(image, fields)
        want = build(freqs, ga, gb, read_rows(image, ROW_SET[select]), gain_table, ln)
        for g, w in zip(got, want, strict=True):
            total += len(g)
            bad += sum(x != y for x, y in zip(g, w, strict=True))
    return total, bad


def main(argv: list[str]) -> int:  # pragma: no cover - needs unicorn and the firmware
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("cmd", choices=["verify"])
    ap.add_argument("code", type=Path)
    ap.add_argument("--cases", type=int, default=200)
    ap.add_argument("--seed", type=int, default=1)
    a = ap.parse_args(argv)
    total, bad = verify(a.code.read_bytes(), a.cases, a.seed)
    print(f"{a.cases} cases, {total} words, {bad} differ")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
