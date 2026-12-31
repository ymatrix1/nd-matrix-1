#!/usr/bin/env python3
"""Verify `CLAV_MODES` against the ARM `kEq % 8` jump table in `bank0_CODE.bin`.

Reads the unpacked OS image (`target/fw_unpacked/bank0_CODE.bin` for v1.66 or the v1.68 image),
locates the Clavinet `kEq` switch (`cmp r5, #1`, `r3 = kEq % 8`, `cmp r3, #7`,
`ldrls pc, [pc, r3, lsl #2]`), decodes each of the 8 jump-table targets (`mov r1, #mode; bl fn`),
checks that all 8 call the same retarget function, and compares the resulting 8-tuple with
`pub const CLAV_MODES` in `crates/nord-core/src/piano/timbre_filter/mod.rs`.

No firmware bytes or disassembly text are stored here (D20/D128).

    uv run python tools/verify_piano_timbre_modes.py target/fw_unpacked/bank0_CODE.bin
"""

from __future__ import annotations

import argparse
import re
import struct
import sys
from dataclasses import dataclass
from pathlib import Path

ARM_BASE = 0xC0000000
CLAV_MODES = (0x0, 0x1, 0x4, 0x5, 0x8, 0x9, 0xC, 0xF)
DEFAULT_RUST_SRC = Path("crates/nord-core/src/piano/timbre_filter/mod.rs")

# Signed `r3 = r0 % 8` clamping, `cmp r3, #7`, `ldrls pc, [pc, r3, lsl #2]`.
_DISPATCH_WORDS = (
    0xE2702000,  # rsbs  r2, r0, #0
    0xE2022007,  # and   r2, r2, #7
    0xE2003007,  # and   r3, r0, #7
    0x52623000,  # rsbpl r3, r2, #0
    0xE3530007,  # cmp   r3, #7
    0x979FF103,  # ldrls pc, [pc, r3, lsl #2]
)
_DISPATCH_PATTERN = struct.pack(f"<{len(_DISPATCH_WORDS)}I", *_DISPATCH_WORDS)
_CMP_R5_1 = 0xE3550001
_MOV_R1_IMM_MASK = 0xFFFFFF00
_MOV_R1_IMM_VAL = 0xE3A01000
_BL_MASK = 0xFF000000
_BL_VAL = 0xEB000000


@dataclass(frozen=True)
class ClavJumpTable:
    """Decoded Clavinet `kEq` jump table from an unpacked `bank0_CODE.bin`."""

    table_addr: int
    callee_addr: int
    modes: tuple[int, ...]
    family_guard_ok: bool


def _decode_bl(addr: int, word: int) -> int | None:
    if (word & _BL_MASK) != _BL_VAL:
        return None
    imm = word & 0x00FFFFFF
    if imm & 0x00800000:
        imm -= 0x01000000
    return (addr + 8 + (imm << 2)) & 0xFFFFFFFF


def extract_clav_modes(code: bytes) -> ClavJumpTable:
    """Locate and decode the 8-entry Clavinet `kEq` jump table in `code`."""
    idx = code.find(_DISPATCH_PATTERN)
    if idx < 0:
        raise ValueError("Clav kEq jump table dispatch pattern not found in code image")
    # `cmp r5, #1` sits 12 bytes before `rsbs r2, r0, #0` (cmp, mov, bne).
    family_guard_ok = idx >= 12 and struct.unpack_from("<I", code, idx - 12)[0] == _CMP_R5_1
    # Jump table starts immediately after the fallback `b` following `ldrls pc, ...`.
    table_off = idx + len(_DISPATCH_PATTERN) + 4
    if table_off + 8 * 4 > len(code):
        raise ValueError("Clav kEq jump table extends past end of code image")

    modes: list[int] = []
    callees: set[int] = set()
    for keq in range(8):
        target = struct.unpack_from("<I", code, table_off + 4 * keq)[0]
        off = target - ARM_BASE
        if off < 0 or off + 12 > len(code):
            raise ValueError(f"kEq {keq} target {target:#x} is outside code image")
        _ldr, mov_w, bl_w = struct.unpack_from("<3I", code, off)
        if (mov_w & _MOV_R1_IMM_MASK) != _MOV_R1_IMM_VAL:
            raise ValueError(f"kEq {keq} target {target:#x} missing mov r1, #imm ({mov_w:#010x})")
        callee = _decode_bl(target + 8, bl_w)
        if callee is None:
            raise ValueError(f"kEq {keq} target {target:#x} missing bl ({bl_w:#010x})")
        modes.append(mov_w & 0xFF)
        callees.add(callee)

    if len(callees) != 1:
        raise ValueError(f"kEq targets call multiple functions: {sorted(hex(c) for c in callees)}")

    return ClavJumpTable(
        table_addr=ARM_BASE + table_off,
        callee_addr=next(iter(callees)),
        modes=tuple(modes),
        family_guard_ok=family_guard_ok,
    )


def parse_rust_clav_modes(rust_src: Path) -> tuple[int, ...]:
    """Extract the 8 integers from `pub const CLAV_MODES: [u8; 8] = [...];`."""
    text = rust_src.read_text(encoding="utf-8")
    m = re.search(r"pub const CLAV_MODES:\s*\[u8;\s*8\]\s*=\s*\[([^\]]+)\];", text)
    if not m:
        raise ValueError(f"CLAV_MODES definition not found in {rust_src}")
    return tuple(int(tok.strip(), 0) for tok in m.group(1).split(",") if tok.strip())


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("code", type=Path, help="unpacked bank0_CODE.bin")
    ap.add_argument("--rust-src", type=Path, default=DEFAULT_RUST_SRC)
    ns = ap.parse_args(argv)

    table = extract_clav_modes(ns.code.read_bytes())
    rust_modes = parse_rust_clav_modes(ns.rust_src)
    ok = table.family_guard_ok and table.modes == rust_modes == CLAV_MODES

    print(
        f"table={table.table_addr:#x} callee={table.callee_addr:#x} "
        f"family_guard={'ok' if table.family_guard_ok else 'MISSING'}"
    )
    print(f"firmware: {[hex(m) for m in table.modes]}")
    print(f"rust_src: {[hex(m) for m in rust_modes]}")
    print("MATCH" if ok else "MISMATCH")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
