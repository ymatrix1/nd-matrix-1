#!/usr/bin/env python3
"""List the code that can talk on the ARM's SPI ports (OQ45 b, docs/research/audio-clock.md s11).

    python tools/arm_spi_users.py target/fw_unpacked/bank0_CODE.bin
    python tools/arm_spi_users.py target/fw_unpacked168/bank0_CODE.bin

A driver gets an SPI port from one function, the port constructor: the only code that loads the
SPI1 base `0x01E12000`. A transaction needs a data format in one of the `SPIFMT0..3` registers
(port `+0x50..+0x5C`). Every format set-up starts with `BIC rd, rn, #0x3F000000` (clear the wait
delay) and a `STR` to that register, so the functions that hold this pair are all the places that
set one up. The tool prints the callers of the constructor and of each such function. Function
starts are the nearest `PUSH {.., lr}` above an address. Only addresses are printed, never
firmware bytes (D20, D128). Calls through a register (vtables) are not seen.
"""

from __future__ import annotations

import argparse
import struct
import sys
from dataclasses import dataclass
from pathlib import Path

LOAD_BASE = 0xC0000000
SPI1_BASE = 0x01E12000


def words(code: bytes) -> tuple[int, ...]:
    n = len(code) // 4
    return struct.unpack(f"<{n}I", code[: 4 * n])


def literal_loads(w: tuple[int, ...], value: int) -> list[int]:
    """Addresses of the `LDR rX, [pc, #n]` instructions that load the pool word `value`."""
    out = []
    for i, ins in enumerate(w):
        if ins & 0xFF7F0000 != 0xE51F0000:
            continue
        step = (ins & 0xFFF) // 4
        j = i + 2 + (step if ins & 0x00800000 else -step)
        if 0 <= j < len(w) and w[j] == value:
            out.append(LOAD_BASE + 4 * i)
    return out


def bl_target(ins: int, addr: int) -> int | None:
    """Target of an unconditional `BL` at `addr`, else `None`."""
    if ins >> 24 != 0xEB:
        return None
    off = ins & 0xFFFFFF
    if off & 0x800000:
        off -= 0x1000000
    return (addr + 8 + 4 * off) & 0xFFFFFFFF


def callers(w: tuple[int, ...], target: int) -> list[int]:
    return [
        LOAD_BASE + 4 * i for i, ins in enumerate(w) if bl_target(ins, LOAD_BASE + 4 * i) == target
    ]


def function_start(w: tuple[int, ...], addr: int) -> int:
    """Nearest `STMDB sp!, {.., lr}` at or above `addr`."""
    for i in range((addr - LOAD_BASE) // 4, -1, -1):
        if w[i] & 0xFFFF4000 == 0xE92D4000:
            return LOAD_BASE + 4 * i
    raise ValueError(f"no function prologue above 0x{addr:08x}")


def format_sites(w: tuple[int, ...]) -> list[tuple[int, int]]:
    """`(address, register offset)` of every `BIC #0x3F000000` + `STR` to `SPIFMT0..3`."""
    out = []
    for i, ins in enumerate(w[:-1]):
        if ins & 0xFFF00FFF != 0xE3C0043F:
            continue
        nxt = w[i + 1]
        if nxt & 0xFFF00000 == 0xE5800000 and nxt & 0xFFF in (0x50, 0x54, 0x58, 0x5C):
            out.append((LOAD_BASE + 4 * i, nxt & 0xFFF))
    return out


@dataclass(frozen=True)
class SpiUsers:
    port_ctor: int
    #: Functions that call the port constructor.
    port_users: list[int]
    #: Function holding a format set-up to the functions that call it.
    formats: dict[int, list[int]]


def calling_functions(w: tuple[int, ...], target: int) -> list[int]:
    return sorted({function_start(w, a) for a in callers(w, target)})


def spi_users(code: bytes) -> SpiUsers:
    w = words(code)
    starts = sorted({function_start(w, a) for a in literal_loads(w, SPI1_BASE)})
    if len(starts) != 1:
        raise ValueError(f"expected one function that loads SPI1, found {len(starts)}")
    setters = sorted({function_start(w, a) for a, _ in format_sites(w)})
    return SpiUsers(
        port_ctor=starts[0],
        port_users=calling_functions(w, starts[0]),
        formats={f: calling_functions(w, f) for f in setters},
    )


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("code")
    args = ap.parse_args(argv)
    u = spi_users(Path(args.code).read_bytes())
    print(f"port constructor 0x{u.port_ctor:08x}, called by:")
    for a in u.port_users:
        print(f"  0x{a:08x}")
    for f, users in u.formats.items():
        print(f"format set-up in 0x{f:08x}, called by: {' '.join(f'0x{a:08x}' for a in users)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
