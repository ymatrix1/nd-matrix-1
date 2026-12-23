#!/usr/bin/env python3
"""A small interpreter for the PRU instructions the FX delay program of the Nord Stage 4 uses.

The AM1808 PRU is a 32-bit core with byte and word register fields. Supported: the ALU group
(`add sub rsb lsl lsr and or xor not min max clr set`), `ldi`, `jmp`, `lmbd`, the quick branches,
and the burst loads and stores (`lbbo sbbo lbco sbco`). Encodings are those of TI's PRU assembly
guide; anything else raises. Used by `tools/pru_delay.py` (`docs/research/fx-delay-pru.md`).
"""

from __future__ import annotations

import struct

# field selector -> (byte offset, byte width): b0..b3, w0..w2, the whole register
FIELDS = ((0, 1), (1, 1), (2, 1), (3, 1), (0, 2), (1, 2), (2, 2), (0, 4))


def signed10(v: int) -> int:
    return v - 0x400 if v & 0x200 else v


class Pru:
    """Registers, a sparse byte memory, the constant table and the program."""

    def __init__(self, program: bytes, constants: dict[int, int]) -> None:
        self.code = [w for (w,) in struct.iter_unpack("<I", program)]
        self.constants = constants
        self.regs = [0] * 32
        self.mem: dict[int, int] = {}
        self.pc = 0
        #: `r31` reads are the event inputs, not what was written to it
        self.events = 0
        #: `(address, bytes)` of every store, and `(address, length)` of every load
        self.stores: list[tuple[int, bytes]] = []
        self.loads: list[tuple[int, int]] = []

    def read_reg(self, field: int) -> int:
        offset, width = FIELDS[field >> 5]
        value = self.events if field & 31 == 31 else self.regs[field & 31]
        return (value >> (8 * offset)) & ((1 << (8 * width)) - 1)

    def write_reg(self, field: int, value: int) -> None:
        offset, width = FIELDS[field >> 5]
        mask = ((1 << (8 * width)) - 1) << (8 * offset)
        reg = field & 31
        self.regs[reg] = (self.regs[reg] & ~mask | (value << (8 * offset)) & mask) & 0xFFFFFFFF

    def peek(self, address: int, length: int) -> bytes:
        return bytes(self.mem.get(address + i, 0) for i in range(length))

    def poke(self, address: int, data: bytes) -> None:
        for i, byte in enumerate(data):
            self.mem[address + i] = byte

    def _burst(self, insn: int, top: int) -> None:
        load = (insn >> 28) & 1
        code = ((insn >> 25) & 7) << 4 | ((insn >> 13) & 7) << 1 | (insn >> 7) & 1
        length = code + 1 if code < 124 else (self.regs[0] >> (8 * (code - 124))) & 0xFF
        offset = (insn >> 16) & 0xFF
        offset = offset if insn >> 24 & 1 else self.read_reg(offset)
        base_index = (insn >> 8) & 31
        base = self.regs[base_index] if top == 7 else self.constants[base_index]
        address = (base + offset) & 0xFFFFFFFF
        first = 4 * (insn & 31) + ((insn >> 5) & 3)  # byte index in the register file
        if load:
            self.loads.append((address, length))
            for i, byte in enumerate(self.peek(address, length)):
                reg, at = divmod(first + i, 4)
                self.regs[reg] = self.regs[reg] & ~(0xFF << (8 * at)) | byte << (8 * at)
        else:
            data = bytes(
                (self.regs[(first + i) // 4] >> (8 * ((first + i) % 4))) & 0xFF
                for i in range(length)
            )
            self.stores.append((address, data))
            self.poke(address, data)

    def _alu(self, op: int, a: int, b: int) -> int:
        ops = {
            0: lambda: a + b, 2: lambda: a - b, 4: lambda: a << (b & 31),
            5: lambda: a >> (b & 31), 6: lambda: b - a, 8: lambda: a & b, 9: lambda: a | b,
            10: lambda: a ^ b, 11: lambda: ~a, 12: lambda: min(a, b), 13: lambda: max(a, b),
            14: lambda: a & ~(1 << (b & 31)), 15: lambda: a | 1 << (b & 31),
        }  # fmt: skip
        if op not in ops:
            raise NotImplementedError(f"alu op {op}")
        return ops[op]() & 0xFFFFFFFF

    def step(self) -> None:
        insn = self.code[self.pc]
        top, rd = insn >> 29, insn & 0xFF
        rs1, rs2 = (insn >> 8) & 0xFF, (insn >> 16) & 0xFF
        immediate = (insn >> 24) & 1
        nxt = self.pc + 1
        if top == 0:
            b = rs2 if immediate else self.read_reg(rs2)
            self.write_reg(rd, self._alu((insn >> 25) & 15, self.read_reg(rs1), b))
        elif top == 1:
            sub, imm = (insn >> 25) & 15, (insn >> 8) & 0xFFFF
            if sub == 0:
                nxt = imm if immediate else self.read_reg(rs2)
            elif sub == 2:
                self.write_reg(rd, imm)
            elif sub == 3:
                want = (rs2 if immediate else self.read_reg(rs2)) & 1
                value = self.read_reg(rs1) if want else ~self.read_reg(rs1) & 0xFFFFFFFF
                self.write_reg(rd, value.bit_length() - 1 if value else 32)
            else:
                raise NotImplementedError(f"format 2 op {sub} at {self.pc}")
        elif top in (2, 3, 6):
            target = self.pc + signed10(((insn >> 25) & 3) << 8 | rd)
            reg = self.read_reg(rs1)
            operand = rs2 if immediate else self.read_reg(rs2)
            if top == 6:
                bit = reg >> (operand & 31) & 1
                taken = bit == (1 if (insn >> 27) & 3 == 2 else 0)
            else:
                # the condition reads "operand <cond> register": bit 0 lt, bit 1 eq, bit 2 gt
                cond = (insn >> 27) & 7
                taken = bool(
                    cond & 1 and operand < reg or cond & 2 and operand == reg
                    or cond & 4 and operand > reg
                )  # fmt: skip
            nxt = target if taken else nxt
        elif top in (4, 7):
            self._burst(insn, top)
        else:
            raise NotImplementedError(f"instruction {insn:#010x} at {self.pc}")
        self.pc = nxt

    def run_to(self, pc: int, limit: int = 100_000) -> None:
        """Executes until the next arrival at `pc` (at least one instruction)."""
        for _ in range(limit):
            self.step()
            if self.pc == pc:
                return
        raise RuntimeError(f"pc {pc} not reached")
