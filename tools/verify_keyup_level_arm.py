#!/usr/bin/env python3
"""Verify the ARM key-up meter clamp, scale, and minimum-voice law in OS v1.66 `bank0_CODE.bin`.

Decodes the ARM32 data-processing and branch instructions at `0xC003A918..0xC003A9F4` (without
embedding firmware bytes or disassembly) and checks the facts referenced by
`crates/nord-core/src/piano/key_up_level.rs`:

- Initial best attenuation sentinel `sb = 1000` (`0xC003A918`).
- Meter byte offset `-100` (`0xC003A9C0`), clamped to `-96..=-1`
  (`0xC003A91C`, `0xC003A9C4..0xC003A9DC`).
- Scale `X = -5 * byte` (`0xC003A9E0..0xC003A9E4`), giving `5..=480` over `-96..=-1`.
- Minimum selection across matching voices (`0xC003A95C..0xC003A968`).
- Early return when no voice matched (`0xC003A9EC..0xC003A9F4`).

Usage:
    uv run python tools/verify_keyup_level_arm.py target/fw_unpacked/bank0_CODE.bin
"""

from __future__ import annotations

import argparse
import struct
import sys
from dataclasses import dataclass, fields
from pathlib import Path

BASE_ADDR = 0xC0000000
FUNC_BASE = 0xC003A8E4

ADDR_INIT_SENTINEL = 0xC003A918
ADDR_INIT_UPPER = 0xC003A91C
ADDR_CMP_BEST = 0xC003A95C
ADDR_BLE_SKIP = 0xC003A960
ADDR_MOV_BEST = 0xC003A968
ADDR_SUB_OFFSET = 0xC003A9C0
ADDR_CMP_UPPER = 0xC003A9C4
ADDR_MOVGE_UPPER = 0xC003A9C8
ADDR_CMP_FLAG = 0xC003A9CC
ADDR_BNE_TABLE = 0xC003A9D0
ADDR_INIT_LOWER = 0xC003A9D4
ADDR_CMP_LOWER = 0xC003A9D8
ADDR_MOVLT_LOWER = 0xC003A9DC
ADDR_SCALE_1 = 0xC003A9E0
ADDR_SCALE_2 = 0xC003A9E4
ADDR_LDR_FOUND = 0xC003A9EC
ADDR_CMP_FOUND = 0xC003A9F0
ADDR_BEQ_RETURN = 0xC003A9F4

COND_EQ = 0x0
COND_NE = 0x1
COND_GE = 0xA
COND_LT = 0xB
COND_LE = 0xD
COND_AL = 0xE

OP_RSB = 0x3
OP_SUB = 0x2
OP_CMP = 0xA
OP_MOV = 0xD
OP_MVN = 0xF


@dataclass(frozen=True)
class KeyUpArmFacts:
    sentinel_x: int
    upper_db_byte: int
    lower_db_byte: int
    raw_offset: int
    scale_mul: int
    scale_range: tuple[int, int]
    no_voice_returns: bool


def _read_u32(image: bytes, addr: int) -> int:
    off = addr - BASE_ADDR
    if off < 0 or off + 4 > len(image):
        raise ValueError(f"address {addr:#x} outside image")
    (word,) = struct.unpack_from("<I", image, off)
    return word


def _rot_imm(imm12: int) -> int:
    rot = ((imm12 >> 8) & 0xF) * 2
    val = imm12 & 0xFF
    if rot == 0:
        return val
    return ((val >> rot) | (val << (32 - rot))) & 0xFFFFFFFF


def _to_i32(val: int) -> int:
    val &= 0xFFFFFFFF
    return val - 0x100000000 if val & 0x80000000 else val


def _decode_dp_imm(word: int) -> tuple[int, int, int, int, int] | None:
    """Return (cond, opcode, rn, rd, imm32) for an ARM data-processing immediate instruction."""
    if ((word >> 25) & 0x7) != 0b001:
        return None
    cond = (word >> 28) & 0xF
    opcode = (word >> 21) & 0xF
    rn = (word >> 16) & 0xF
    rd = (word >> 12) & 0xF
    imm = _rot_imm(word & 0xFFF)
    return cond, opcode, rn, rd, imm


def _decode_dp_reg(word: int) -> tuple[int, int, int, int, int, int, int] | None:
    """Return (cond, opcode, rn, rd, shift_imm, shift_type, rm) for DP reg-shift-by-imm."""
    if ((word >> 25) & 0x7) != 0b000 or (word & (1 << 4)):
        return None
    cond = (word >> 28) & 0xF
    opcode = (word >> 21) & 0xF
    rn = (word >> 16) & 0xF
    rd = (word >> 12) & 0xF
    shift_imm = (word >> 7) & 0x1F
    shift_type = (word >> 5) & 0x3
    rm = word & 0xF
    return cond, opcode, rn, rd, shift_imm, shift_type, rm


def _branch_target(addr: int, word: int) -> tuple[int, int] | None:
    """Return (cond, target_addr) for an ARM B instruction."""
    if ((word >> 24) & 0xF) != 0b1010:
        return None
    cond = (word >> 28) & 0xF
    imm24 = word & 0xFFFFFF
    if imm24 & 0x800000:
        imm24 -= 0x1000000
    return cond, addr + 8 + (imm24 << 2)


def _eval_scale_pair(w1: int, w2: int, byte_val: int) -> int:
    """Execute the two RSB-with-LSL instructions in 32-bit arithmetic on `r2 = byte_val`."""
    regs = {2: byte_val & 0xFFFFFFFF}
    for w in (w1, w2):
        dec = _decode_dp_reg(w)
        if dec is None:
            raise ValueError("scale instruction is not DP reg-shift-imm")
        cond, opcode, rn, rd, shift_imm, shift_type, rm = dec
        if cond != COND_AL or opcode != OP_RSB or shift_type != 0:
            raise ValueError(f"unexpected scale instruction op={opcode} shift_type={shift_type}")
        shifted = (regs[rm] << shift_imm) & 0xFFFFFFFF
        regs[rd] = (shifted - regs[rn]) & 0xFFFFFFFF
    return _to_i32(regs[2])


def verify_image(image: bytes) -> KeyUpArmFacts:
    """Decode and verify the key-up meter clamp, scale, and minimum-voice logic."""
    init_s = _decode_dp_imm(_read_u32(image, ADDR_INIT_SENTINEL))
    if init_s is None or init_s[:4] != (COND_AL, OP_MOV, 0, 9):
        raise ValueError("missing initial sentinel MOV r9, #imm")
    sentinel_x = init_s[4]

    init_u = _decode_dp_imm(_read_u32(image, ADDR_INIT_UPPER))
    if init_u is None or init_u[:4] != (COND_AL, OP_MVN, 0, 11):
        raise ValueError("missing upper clamp MVN r11, #imm")
    upper_db = _to_i32(~init_u[4])

    sub_off = _decode_dp_imm(_read_u32(image, ADDR_SUB_OFFSET))
    if sub_off is None or sub_off[:4] != (COND_AL, OP_SUB, 1, 2):
        raise ValueError("missing meter offset SUB r2, r1, #imm")
    raw_offset = sub_off[4]

    cmp_u = _decode_dp_reg(_read_u32(image, ADDR_CMP_UPPER))
    mov_u = _decode_dp_reg(_read_u32(image, ADDR_MOVGE_UPPER))
    if cmp_u != (COND_AL, OP_CMP, 2, 0, 0, 0, 11) or mov_u != (COND_GE, OP_MOV, 0, 2, 0, 0, 11):
        raise ValueError("missing upper clamp CMP r2, r11; MOVGE r2, r11")

    cmp_flag = _decode_dp_imm(_read_u32(image, ADDR_CMP_FLAG))
    bne_tab = _branch_target(ADDR_CMP_FLAG + 4, _read_u32(image, ADDR_BNE_TABLE))
    if cmp_flag != (COND_AL, OP_CMP, 12, 0, 0) or bne_tab is None or bne_tab[0] != COND_NE:
        raise ValueError("missing table-path branch CMP r12, #0; BNE")

    init_l = _decode_dp_imm(_read_u32(image, ADDR_INIT_LOWER))
    if init_l is None or init_l[:4] != (COND_AL, OP_MVN, 0, 1):
        raise ValueError("missing lower clamp MVN r1, #imm")
    lower_db = _to_i32(~init_l[4])

    cmp_l = _decode_dp_reg(_read_u32(image, ADDR_CMP_LOWER))
    mov_l = _decode_dp_reg(_read_u32(image, ADDR_MOVLT_LOWER))
    if cmp_l != (COND_AL, OP_CMP, 2, 0, 0, 0, 1) or mov_l != (COND_LT, OP_MOV, 0, 2, 0, 0, 1):
        raise ValueError("missing lower clamp CMP r2, r1; MOVLT r2, r1")

    w1 = _read_u32(image, ADDR_SCALE_1)
    w2 = _read_u32(image, ADDR_SCALE_2)
    scale_vals = [_eval_scale_pair(w1, w2, b) for b in range(lower_db, upper_db + 1)]
    muls = {v // b for b, v in zip(range(lower_db, upper_db + 1), scale_vals, strict=True)}
    if muls != {-5}:
        raise ValueError(f"unexpected meter scale multiplier(s): {sorted(muls)}")
    if any(v != -5 * b for b, v in zip(range(lower_db, upper_db + 1), scale_vals, strict=True)):
        raise ValueError("meter scale is not exact -5 * byte")

    cmp_best = _decode_dp_reg(_read_u32(image, ADDR_CMP_BEST))
    ble_skip = _branch_target(ADDR_BLE_SKIP, _read_u32(image, ADDR_BLE_SKIP))
    mov_best = _decode_dp_reg(_read_u32(image, ADDR_MOV_BEST))
    if cmp_best != (COND_AL, OP_CMP, 9, 0, 0, 0, 2):
        raise ValueError("missing min-X compare CMP r9, r2")
    if ble_skip is None or ble_skip[0] != COND_LE:
        raise ValueError("missing min-X skip BLE")
    if mov_best != (COND_AL, OP_MOV, 0, 9, 0, 0, 2):
        raise ValueError("missing min-X update MOV r9, r2")

    ldr_found = _read_u32(image, ADDR_LDR_FOUND)
    is_ldr_sp_14 = (
        ((ldr_found >> 20) & 0xFFF) == 0xE59
        and ((ldr_found >> 16) & 0xF) == 13
        and ((ldr_found >> 12) & 0xF) == 3
        and (ldr_found & 0xFFF) == 0x14
    )
    cmp_found = _decode_dp_imm(_read_u32(image, ADDR_CMP_FOUND))
    beq_ret = _branch_target(ADDR_BEQ_RETURN, _read_u32(image, ADDR_BEQ_RETURN))
    no_voice_returns = (
        is_ldr_sp_14
        and cmp_found == (COND_AL, OP_CMP, 3, 0, 0)
        and beq_ret is not None
        and beq_ret[0] == COND_EQ
        and beq_ret[1] == 0xC003AA74
    )

    return KeyUpArmFacts(
        sentinel_x=sentinel_x,
        upper_db_byte=upper_db,
        lower_db_byte=lower_db,
        raw_offset=raw_offset,
        scale_mul=-5,
        scale_range=(min(scale_vals), max(scale_vals)),
        no_voice_returns=no_voice_returns,
    )


EXPECTED = KeyUpArmFacts(
    sentinel_x=1000,
    upper_db_byte=-1,
    lower_db_byte=-96,
    raw_offset=100,
    scale_mul=-5,
    scale_range=(5, 480),
    no_voice_returns=True,
)


def mismatches(facts: KeyUpArmFacts) -> list[str]:
    """Fields of `facts` that differ from the law `key_up_level.rs` cites."""
    return [
        f"{f.name}={getattr(facts, f.name)} (expected {getattr(EXPECTED, f.name)})"
        for f in fields(KeyUpArmFacts)
        if getattr(facts, f.name) != getattr(EXPECTED, f.name)
    ]


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("bank0_code", type=Path, help="path to unpacked bank0_CODE.bin")
    args = ap.parse_args(argv)
    if not args.bank0_code.is_file():
        print(f"error: {args.bank0_code} not found", file=sys.stderr)
        return 2
    facts = verify_image(args.bank0_code.read_bytes())
    bad = mismatches(facts)
    if bad:
        print(f"FAILED key-up ARM meter law: {'; '.join(bad)}", file=sys.stderr)
        return 1
    print(
        f"VERIFIED key-up ARM meter law (OS v1.66 {FUNC_BASE:#x}): "
        f"sentinel_x={facts.sentinel_x}, "
        f"raw_offset=-{facts.raw_offset}, "
        f"clamp=[{facts.lower_db_byte}, {facts.upper_db_byte}] dB, "
        f"scale={facts.scale_mul}*byte -> [{facts.scale_range[0]}, {facts.scale_range[1]}], "
        f"no_voice_returns={facts.no_voice_returns}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
