#!/usr/bin/env python3
"""Verify telemetry and sostenuto hold claims against OS v1.66 ARM images.

Checks static invariants referenced by:
- crates/nord-core/src/lle_io/telemetry.rs (OLED_COUNT, OLED_BYTES, LED_POSITIONS, page layout)
- crates/nord-core/src/engine/sustain_hold.rs (KeyMgr sostenuto single-flag guard and latch)

Uses pure stdlib ARM instruction decoding (no raw firmware bytes or disassembly stored).
Exits 0 with SKIP if local firmware images are absent.
"""

from __future__ import annotations

import argparse
import ast
import operator
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TELEMETRY_RS = ROOT / "crates" / "nord-core" / "src" / "lle_io" / "telemetry.rs"

CODE_BASE = 0xC0000000
SRAM_BASE = 0x80000000

DEFAULT_CODE = Path(r"target/fw_unpacked/bank0_CODE.bin")
DEFAULT_SRAM = Path(r"target/fw_unpacked/bank0_SRAM.bin")


_OPS = {ast.Add: operator.add, ast.Mult: operator.mul, ast.Div: operator.floordiv}


def _eval(node: ast.expr) -> int:
    if isinstance(node, ast.Constant) and isinstance(node.value, int):
        return node.value
    if isinstance(node, ast.BinOp) and type(node.op) in _OPS:
        return _OPS[type(node.op)](_eval(node.left), _eval(node.right))
    raise ValueError(f"unsupported constant expression: {ast.dump(node)}")


def rust_const(name: str, path: Path = TELEMETRY_RS) -> int:
    """Value of `pub const <name>: usize = <+ * / expression>;` in a Rust source file."""
    src = path.read_text(encoding="utf-8")
    m = re.search(rf"pub const {name}: usize = ([^;]+);", src)
    if not m:
        raise ValueError(f"const {name} not found in {path}")
    return _eval(ast.parse(m.group(1), mode="eval").body)


def _ror32(val: int, shift: int) -> int:
    shift &= 31
    if shift == 0:
        return val & 0xFFFFFFFF
    return ((val >> shift) | (val << (32 - shift))) & 0xFFFFFFFF


def _u32(buf: bytes, base: int, addr: int) -> int:
    return struct.unpack_from("<I", buf, addr - base)[0]


def _decode_imm12(insn: int) -> int:
    rot = ((insn >> 8) & 0xF) * 2
    imm = insn & 0xFF
    return _ror32(imm, rot)


def _decode_dp_imm(insn: int) -> tuple[int, int, int, int, int]:
    """Return (cond, opcode, rn, rd, imm) for ARM data-processing immediate."""
    cond = (insn >> 28) & 0xF
    opcode = (insn >> 21) & 0xF
    rn = (insn >> 16) & 0xF
    rd = (insn >> 12) & 0xF
    imm = _decode_imm12(insn)
    return cond, opcode, rn, rd, imm


def _decode_ls_imm(insn: int) -> tuple[int, bool, bool, int, int, int]:
    """Return (cond, is_load, is_byte, rn, rd, signed_offset) for LDR/STR imm."""
    cond = (insn >> 28) & 0xF
    is_load = bool((insn >> 20) & 1)
    is_byte = bool((insn >> 22) & 1)
    is_add = bool((insn >> 23) & 1)
    rn = (insn >> 16) & 0xF
    rd = (insn >> 12) & 0xF
    off = insn & 0xFFF
    return cond, is_load, is_byte, rn, rd, (off if is_add else -off)


def _decode_bl_target(addr: int, insn: int) -> int | None:
    if (insn & 0x0F000000) != 0x0B000000:
        return None
    imm = insn & 0x00FFFFFF
    if imm & 0x00800000:
        imm |= ~0x00FFFFFF
    return (addr + 8 + (imm << 2)) & 0xFFFFFFFF


def _is_mov_imm(insn: int, rd: int, val: int) -> bool:
    if ((insn >> 25) & 7) != 1:
        return False
    _, op, _, got_rd, imm = _decode_dp_imm(insn)
    return op == 0xD and got_rd == rd and imm == val


def _is_cmp_imm(insn: int, rn: int, val: int) -> bool:
    if ((insn >> 25) & 7) != 1:
        return False
    _, op, got_rn, _, imm = _decode_dp_imm(insn)
    return op == 0xA and got_rn == rn and imm == val


def _is_add_imm(insn: int, rn: int, rd: int, val: int) -> bool:
    if ((insn >> 25) & 7) != 1:
        return False
    _, op, got_rn, got_rd, imm = _decode_dp_imm(insn)
    return op == 0x4 and got_rn == rn and got_rd == rd and imm == val


def _is_ls_imm(
    insn: int,
    *,
    is_load: bool,
    is_byte: bool,
    rn: int,
    rd: int,
    offset: int,
    cond: int | None = None,
) -> bool:
    if ((insn >> 25) & 7) != 2:
        return False
    got_cond, got_load, got_byte, got_rn, got_rd, got_off = _decode_ls_imm(insn)
    if cond is not None and got_cond != cond:
        return False
    return (
        got_load == is_load
        and got_byte == is_byte
        and got_rn == rn
        and got_rd == rd
        and got_off == offset
    )


def _is_add_lsl(insn: int, *, rn: int, rd: int, rm: int, shift: int) -> bool:
    """`add rd, rn, rm, lsl #shift`."""
    return (
        ((insn >> 25) & 7) == 0
        and ((insn >> 21) & 0xF) == 0x4
        and ((insn >> 16) & 0xF) == rn
        and ((insn >> 12) & 0xF) == rd
        and (insn & 0xF) == rm
        and ((insn >> 4) & 7) == 0
        and ((insn >> 7) & 0x1F) == shift
    )


def _is_beq(addr: int, insn: int, target: int) -> bool:
    if (insn >> 24) != 0x0A:  # cond EQ, branch without link
        return False
    imm = insn & 0x00FFFFFF
    if imm & 0x00800000:
        imm |= ~0x00FFFFFF
    return (addr + 8 + (imm << 2)) & 0xFFFFFFFF == target


def verify_oled_count(code: bytes) -> tuple[bool, str]:
    """OLED_COUNT == 2: board bring-up passes r0=2 to OLED init 0xC00770B4."""
    mov_ok = _is_mov_imm(_u32(code, CODE_BASE, 0xC024B6D8), rd=0, val=2)
    bl_dest = _decode_bl_target(0xC024B6E0, _u32(code, CODE_BASE, 0xC024B6E0))
    count = rust_const("OLED_COUNT")
    ok = mov_ok and bl_dest == 0xC00770B4 and count == 2
    return ok, f"OLED_COUNT={count} call={bl_dest or 0:#x} mov_r0_2={mov_ok}"


def verify_oled_bytes_and_layout(code: bytes) -> tuple[bool, str]:
    """OLED_BYTES == 1024 and page layout (128 B/page, 64 rows)."""
    cmd_b0 = _is_mov_imm(_u32(code, CODE_BASE, 0xC0076944), rd=1, val=0xB0)
    cmd_10 = _is_mov_imm(_u32(code, CODE_BASE, 0xC0076968), rd=1, val=0x10)
    fb_ptr = _is_ls_imm(
        _u32(code, CODE_BASE, 0xC0076988), is_load=True, is_byte=False, rn=4, rd=1, offset=0x18
    )
    fb_len = _is_mov_imm(_u32(code, CODE_BASE, 0xC007698C), rd=2, val=1024)
    height_64 = _is_mov_imm(_u32(code, CODE_BASE, 0xC007746C), rd=0, val=64)
    # Draw routine 0xC0040708: add r3, r3, r2, lsl #7 (128 bytes per page)
    stride_ok = _is_add_lsl(_u32(code, CODE_BASE, 0xC0040708), rn=3, rd=3, rm=2, shift=7)
    size = rust_const("OLED_BYTES")
    ok = cmd_b0 and cmd_10 and fb_ptr and fb_len and height_64 and stride_ok and size == 1024
    return (
        ok,
        f"OLED_BYTES={size} b0={cmd_b0} c10={cmd_10} fb={fb_ptr} "
        f"len={fb_len} h64={height_64} stride128={stride_ok}",
    )


def verify_led_positions(code: bytes, sram: bytes) -> tuple[bool, str]:
    """LED_POSITIONS == 8 * (32 + 8 + 32 + 8) = 640 from SRAM panel scan."""
    strobe_limit = _is_cmp_imm(_u32(sram, SRAM_BASE, 0x80001634), rn=3, val=0x100)
    port_base = _is_mov_imm(_u32(sram, SRAM_BASE, 0x80001654), rd=1, val=0x60000000)
    w_p10 = _is_ls_imm(
        _u32(sram, SRAM_BASE, 0x80001660), is_load=False, is_byte=False, rn=1, rd=5, offset=0x10
    )
    b_p14 = _is_ls_imm(
        _u32(sram, SRAM_BASE, 0x80001678), is_load=False, is_byte=True, rn=1, rd=5, offset=0x14
    )
    w_p20 = _is_ls_imm(
        _u32(sram, SRAM_BASE, 0x80001690), is_load=False, is_byte=False, rn=1, rd=5, offset=0x20
    )
    b_p24 = _is_ls_imm(
        _u32(sram, SRAM_BASE, 0x800016B4), is_load=False, is_byte=True, rn=1, rd=5, offset=0x24
    )
    b_strobe = _is_ls_imm(
        _u32(sram, SRAM_BASE, 0x800016B8), is_load=False, is_byte=True, rn=1, rd=4, offset=0x16
    )
    ptrs = []
    for lit_addr in (0x80001704, 0x80001708, 0x8000170C, 0x80001710):
        code_ptr_addr = _u32(sram, SRAM_BASE, lit_addr)
        ptrs.append(_u32(code, CODE_BASE, code_ptr_addr))
    ptrs_ok = ptrs == [0x8000C0C0, 0x8000C0E0, 0x8000C100, 0x8000C120]
    ok = strobe_limit and port_base and w_p10 and b_p14 and w_p20 and b_p24 and b_strobe and ptrs_ok
    positions = rust_const("LED_POSITIONS")
    ok = ok and positions == 640
    return (
        ok,
        f"LED_POSITIONS={positions} limit256={strobe_limit} base={port_base} "
        f"writes=({w_p10},{b_p14},{w_p20},{b_p24}) strobe={b_strobe} ptrs={ptrs_ok}",
    )


def verify_sostenuto_guards(code: bytes) -> tuple[bool, str]:
    """KeyMgr 0xC00C73EC single-flag guard (0xA48), 128-note scan, and full-pedal latch (0xA4C)."""
    is_sost = _is_cmp_imm(_u32(code, CODE_BASE, 0xC00C740C), rn=6, val=0x22)
    is_press = _is_cmp_imm(_u32(code, CODE_BASE, 0xC00C7420), rn=3, val=1)
    is_rel = _is_cmp_imm(_u32(code, CODE_BASE, 0xC00C7428), rn=3, val=0)
    rel_load = _is_ls_imm(
        _u32(code, CODE_BASE, 0xC00C7430), is_load=True, is_byte=False, rn=0, rd=3, offset=0xA48
    )
    rel_guard = _is_cmp_imm(_u32(code, CODE_BASE, 0xC00C7434), rn=3, val=0)
    rel_clear = _is_ls_imm(
        _u32(code, CODE_BASE, 0xC00C7570), is_load=False, is_byte=False, rn=4, rd=3, offset=0xA48
    )
    press_load = _is_ls_imm(
        _u32(code, CODE_BASE, 0xC00C75F8), is_load=True, is_byte=False, rn=0, rd=3, offset=0xA48
    )
    press_guard = _is_cmp_imm(_u32(code, CODE_BASE, 0xC00C75FC), rn=3, val=1)
    scan_start = _is_add_imm(_u32(code, CODE_BASE, 0xC00C7604), rn=0, rd=3, val=0x38)
    scan_end = _is_add_imm(_u32(code, CODE_BASE, 0xC00C7608), rn=0, rd=1, val=0x238)
    sust_load = _is_ls_imm(
        _u32(code, CODE_BASE, 0xC00C7624), is_load=True, is_byte=False, rn=4, rd=3, offset=0x840
    )
    sust_cmp = _is_cmp_imm(_u32(code, CODE_BASE, 0xC00C7628), rn=3, val=1)
    latch_store = _is_ls_imm(
        _u32(code, CODE_BASE, 0xC00C762C),
        is_load=False,
        is_byte=False,
        rn=4,
        rd=3,
        offset=0xA4C,
        cond=0xC,  # GT
    )
    engage_one = _is_mov_imm(_u32(code, CODE_BASE, 0xC00C7630), rd=3, val=1)
    engage_store = _is_ls_imm(
        _u32(code, CODE_BASE, 0xC00C7634), is_load=False, is_byte=False, rn=4, rd=3, offset=0xA48
    )
    branches = [
        _is_beq(addr, _u32(code, CODE_BASE, addr), target)
        for addr, target in (
            (0xC00C7424, 0xC00C75F8),  # press
            (0xC00C7438, 0xC00C75A4),  # release with flag 0 returns
            (0xC00C7600, 0xC00C75A4),  # press with flag 1 returns
        )
    ]
    ok = all(
        [
            *branches,
            is_sost,
            is_press,
            is_rel,
            rel_load,
            rel_guard,
            rel_clear,
            press_load,
            press_guard,
            scan_start,
            scan_end,
            sust_load,
            sust_cmp,
            latch_store,
            engage_one,
            engage_store,
        ]
    )
    return (
        ok,
        f"sostenuto_guard={ok} evt={is_sost} rel=({rel_load},{rel_guard},{rel_clear}) "
        f"press=({press_load},{press_guard},{engage_one},{engage_store}) "
        f"scan=({scan_start},{scan_end}) latch=({sust_load},{sust_cmp},{latch_store}) "
        f"beq={branches}",
    )


def run_all(code: bytes, sram: bytes) -> list[tuple[str, bool, str]]:
    return [
        ("oled_count", *verify_oled_count(code)),
        ("oled_bytes_layout", *verify_oled_bytes_and_layout(code)),
        ("led_positions", *verify_led_positions(code, sram)),
        ("sostenuto_guards", *verify_sostenuto_guards(code)),
    ]


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    ap.add_argument("--code", type=Path, default=DEFAULT_CODE)
    ap.add_argument("--sram", type=Path, default=DEFAULT_SRAM)
    args = ap.parse_args(argv)

    if not args.code.is_file() or not args.sram.is_file():
        print(f"ERROR: missing local firmware image(s): {args.code}, {args.sram}")
        return 2

    code = args.code.read_bytes()
    sram = args.sram.read_bytes()
    results = run_all(code, sram)
    failed = 0
    for name, ok, detail in results:
        status = "OK" if ok else "FAIL"
        print(f"[{status}] {name}: {detail}")
        if not ok:
            failed += 1
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
