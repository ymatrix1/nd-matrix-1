"""Tests of tools/pru_emu.py on hand-encoded instructions (no firmware)."""

import struct
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import pru_emu as pe  # noqa: E402

FULL = 7  # field selector of a whole register


def reg(n: int, sel: int = FULL) -> int:
    return sel << 5 | n


def alu(op: int, rd: int, rs1: int, imm: int) -> int:
    return op << 25 | 1 << 24 | imm << 16 | rs1 << 8 | rd


def ldi(rd: int, imm: int) -> int:
    return 1 << 29 | 2 << 25 | imm << 8 | rd


def branch(cond: int, offset: int, rs1: int, imm: int) -> int:
    offset &= 0x3FF
    return (
        1 << 30 | cond << 27 | (offset >> 8) << 25 | 1 << 24 | imm << 16 | rs1 << 8 | offset & 0xFF
    )


def machine(*words: int) -> pe.Pru:
    return pe.Pru(b"".join(struct.pack("<I", w) for w in words), {3: 0x100})


def run(*words: int) -> pe.Pru:
    pru = machine(*words)
    for _ in words:
        pru.step()
    return pru


def test_fields_read_and_write_parts_of_a_register():
    pru = machine()
    pru.write_reg(reg(1), 0x1122_3344)
    assert pru.read_reg(reg(1, 1)) == 0x33 and pru.read_reg(reg(1, 4)) == 0x3344
    pru.write_reg(reg(1, 2), 0xAB)
    assert pru.regs[1] == 0x11AB_3344
    pru.events = 1 << 30
    pru.regs[31] = 0
    assert pru.read_reg(reg(31)) == 1 << 30


def test_alu_group_and_load_immediate():
    pru = run(
        ldi(reg(1, 4), 0x1234),
        alu(0, reg(2), reg(1), 1),
        alu(2, reg(3), reg(1), 0x35),
        alu(4, reg(4), reg(1), 4),
        alu(12, reg(5), reg(1), 9),
        alu(14, reg(6), reg(1), 2),
    )
    assert pru.regs[2:7] == [0x1235, 0x11FF, 0x12340, 9, 0x1230]


def test_quick_branch_compares_the_operand_with_the_register():
    # qbgt: taken while the operand (10) is greater than the register
    pru = machine(branch(4, 5, reg(1), 10))
    pru.step()
    assert pru.pc == 5
    pru = machine(branch(4, 5, reg(1), 10))
    pru.regs[1] = 10
    pru.step()
    assert pru.pc == 1


def test_bursts_store_and_load_register_bytes():
    # sbco r2, c3, #8, 4 then lbco r3, c3, #8, 4: burst length 4 is encoded as 3
    length = 3
    bits = ((length >> 4) & 7) << 25 | ((length >> 1) & 7) << 13 | (length & 1) << 7
    store = 4 << 29 | bits | 1 << 24 | 8 << 16 | 3 << 8 | 2
    load = store | 1 << 28 | 3
    pru = machine(store, load & ~0x1F | 3)
    pru.regs[2] = 0xDEAD_BEEF
    pru.step()
    pru.step()
    assert pru.stores == [(0x108, b"\xef\xbe\xad\xde")] and pru.loads == [(0x108, 4)]
    assert pru.regs[3] == 0xDEAD_BEEF


def test_unknown_instructions_raise():
    with pytest.raises(NotImplementedError):
        run(5 << 29)
    with pytest.raises(NotImplementedError):
        run(alu(1, reg(1), reg(1), 0))
    with pytest.raises(RuntimeError):
        machine(1 << 29 | 1 << 24).run_to(7, limit=10)
