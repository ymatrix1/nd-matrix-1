//! The PRU instructions the two firmware PRU programs use: PRU0's FX delay (a port of
//! `tools/pru_emu.py`, `docs/research/fx-delay-pru.md`) and PRU1's panel, keybed and control scan
//! (`docs/research/keybed-pru1.md`). The AM17x PRU is a 32-bit core with byte and word register
//! fields. Encodings are those of TI's PRU assembly guide; anything else is an error.

/// Registers of one PRU.
const REGS: usize = 32;
/// Field selector (bits 7..5 of a register operand): b0..b3, w0..w2, the whole register, as
/// `(byte offset, byte width)`.
const FIELDS: [(u32, u32); 8] = [
    (0, 1),
    (1, 1),
    (2, 1),
    (3, 1),
    (0, 2),
    (1, 2),
    (2, 2),
    (0, 4),
];

/// What the program loads from and stores to.
pub trait Memory {
    /// Byte at `address`, `None` when nothing is mapped there.
    fn load(&mut self, address: u32) -> Option<u8>;
    /// Writes a byte; `false` when nothing is mapped there.
    fn store(&mut self, address: u32, byte: u8) -> bool;
}

/// Registers, program and program counter.
#[derive(Clone)]
pub struct Pru {
    pub regs: [u32; REGS],
    /// `r31` reads are the event inputs, not what was written to it.
    pub events: u32,
    /// The constant table entries the program uses, by index.
    pub constants: [u32; REGS],
    code: Vec<u32>,
    pub pc: u32,
}

impl Pru {
    /// The instruction at `pc`, `None` past the program.
    pub fn insn(&self) -> Option<u32> {
        self.code.get(self.pc as usize).copied()
    }

    pub fn new(code: Vec<u32>) -> Self {
        Self {
            regs: [0; REGS],
            events: 0,
            constants: [0; REGS],
            code,
            pc: 0,
        }
    }

    fn read_reg(&self, field: u32) -> u32 {
        let (offset, width) = FIELDS[(field >> 5) as usize & 7];
        let reg = (field & 31) as usize;
        let value = if reg == 31 {
            self.events
        } else {
            self.regs[reg]
        };
        let shifted = value >> (8 * offset);
        if width == 4 {
            shifted
        } else {
            shifted & ((1 << (8 * width)) - 1)
        }
    }

    fn write_reg(&mut self, field: u32, value: u32) {
        let (offset, width) = FIELDS[(field >> 5) as usize & 7];
        let mask = if width == 4 {
            u32::MAX
        } else {
            ((1 << (8 * width)) - 1) << (8 * offset)
        };
        let reg = (field & 31) as usize;
        self.regs[reg] = (self.regs[reg] & !mask) | ((value << (8 * offset)) & mask);
    }

    fn set_byte(&mut self, at: u32, byte: u8) {
        let (reg, shift) = ((at / 4) as usize % REGS, 8 * (at % 4));
        self.regs[reg] = (self.regs[reg] & !(0xFF << shift)) | (u32::from(byte) << shift);
    }

    fn burst(&mut self, insn: u32, top: u32, mem: &mut impl Memory) -> Result<(), String> {
        let load = (insn >> 28) & 1 == 1;
        let code = (((insn >> 25) & 7) << 4) | (((insn >> 13) & 7) << 1) | ((insn >> 7) & 1);
        let length = if code < 124 {
            code + 1
        } else {
            (self.regs[0] >> (8 * (code - 124))) & 0xFF
        };
        let field = (insn >> 16) & 0xFF;
        let offset = if (insn >> 24) & 1 == 1 {
            field
        } else {
            self.read_reg(field)
        };
        let base_index = ((insn >> 8) & 31) as usize;
        let base = if top == 7 {
            self.regs[base_index]
        } else {
            self.constants[base_index]
        };
        let address = base.wrapping_add(offset);
        // byte index in the register file
        let first = 4 * (insn & 31) + ((insn >> 5) & 3);
        for i in 0..length {
            let at = address.wrapping_add(i);
            let unmapped = || format!("PRU: no memory at {at:#010x} (pc {})", self.pc);
            if load {
                let byte = mem.load(at).ok_or_else(unmapped)?;
                self.set_byte(first + i, byte);
            } else {
                let from = first + i;
                let byte = (self.regs[(from / 4) as usize % REGS] >> (8 * (from % 4))) as u8;
                if !mem.store(at, byte) {
                    return Err(unmapped());
                }
            }
        }
        Ok(())
    }

    /// One instruction.
    pub fn step(&mut self, mem: &mut impl Memory) -> Result<(), String> {
        let insn = *self
            .code
            .get(self.pc as usize)
            .ok_or_else(|| format!("PRU: pc {} is outside the program", self.pc))?;
        let (top, rd) = (insn >> 29, insn & 0xFF);
        let (rs1, rs2) = ((insn >> 8) & 0xFF, (insn >> 16) & 0xFF);
        let immediate = (insn >> 24) & 1 == 1;
        let mut next = self.pc.wrapping_add(1);
        let bad = || format!("PRU: instruction {insn:#010x} at {}", self.pc);
        match top {
            0 => {
                let a = self.read_reg(rs1);
                let b = if immediate { rs2 } else { self.read_reg(rs2) };
                let value = match (insn >> 25) & 15 {
                    0 => a.wrapping_add(b),
                    2 => a.wrapping_sub(b),
                    4 => a << (b & 31),
                    5 => a >> (b & 31),
                    6 => b.wrapping_sub(a),
                    8 => a & b,
                    9 => a | b,
                    10 => a ^ b,
                    11 => !a,
                    12 => a.min(b),
                    13 => a.max(b),
                    14 => a & !(1 << (b & 31)),
                    15 => a | (1 << (b & 31)),
                    _ => return Err(bad()),
                };
                self.write_reg(rd, value);
            }
            1 => {
                let imm = (insn >> 8) & 0xFFFF;
                match (insn >> 25) & 15 {
                    0 => next = if immediate { imm } else { self.read_reg(rs2) },
                    1 => {
                        next = if immediate { imm } else { self.read_reg(rs2) };
                        self.write_reg(rd, self.pc.wrapping_add(1));
                    }
                    5 => next = self.pc,
                    2 => self.write_reg(rd, imm),
                    3 => {
                        let want = (if immediate { rs2 } else { self.read_reg(rs2) }) & 1;
                        let value = self.read_reg(rs1);
                        let value = if want == 1 { value } else { !value };
                        let bit = if value == 0 {
                            32
                        } else {
                            31 - value.leading_zeros()
                        };
                        self.write_reg(rd, bit);
                    }
                    _ => return Err(bad()),
                }
            }
            2 | 3 | 6 => {
                let raw = (((insn >> 25) & 3) << 8 | rd) as i32;
                let offset = if raw & 0x200 != 0 { raw - 0x400 } else { raw };
                let reg = self.read_reg(rs1);
                let operand = if immediate { rs2 } else { self.read_reg(rs2) };
                let taken = if top == 6 {
                    let bit = (reg >> (operand & 31)) & 1;
                    bit == u32::from((insn >> 27) & 3 == 2)
                } else {
                    // "operand <cond> register": bit 0 lt, bit 1 eq, bit 2 gt
                    let cond = (insn >> 27) & 7;
                    (cond & 1 != 0 && operand < reg)
                        || (cond & 2 != 0 && operand == reg)
                        || (cond & 4 != 0 && operand > reg)
                };
                if taken {
                    next = self.pc.wrapping_add_signed(offset);
                }
            }
            4 | 7 => self.burst(insn, top, mem)?,
            _ => return Err(bad()),
        }
        self.pc = next;
        Ok(())
    }

    /// Executes until the next arrival at `pc` (at least one instruction).
    pub fn run_to(&mut self, pc: u32, mem: &mut impl Memory) -> Result<(), String> {
        /// ASSUMED: far above one loop of the delay program (a few hundred instructions).
        const LIMIT: u32 = 100_000;
        for _ in 0..LIMIT {
            self.step(mem)?;
            if self.pc == pc {
                return Ok(());
            }
        }
        Err(format!("PRU: pc {pc} not reached"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    struct Sparse(BTreeMap<u32, u8>);

    impl Memory for Sparse {
        fn load(&mut self, a: u32) -> Option<u8> {
            Some(self.0.get(&a).copied().unwrap_or(0))
        }
        fn store(&mut self, a: u32, b: u8) -> bool {
            self.0.insert(a, b);
            true
        }
    }

    /// Full-register operand of `r`.
    const fn w(r: u32) -> u32 {
        0xE0 | r
    }
    const fn alu(op: u32, rd: u32, rs1: u32, imm: u32) -> u32 {
        (op << 25) | (1 << 24) | (imm << 16) | (w(rs1) << 8) | w(rd)
    }
    const fn ldi(rd: u32, imm: u32) -> u32 {
        (1 << 29) | (2 << 25) | (1 << 24) | (imm << 8) | w(rd)
    }

    #[test]
    fn arithmetic_loads_and_stores_and_a_branch() {
        // ldi r1, 0x100; add r2, r1, 5; sbbo r2 -> [r1 + 0], 4; lbbo r3 <- [r1 + 0], 4;
        // qbne back over nothing when r3 == 5 is false
        let burst = |load: u32, reg: u32, base: u32| {
            // length 4: code 3 = bits 3..1 = 1, bit 0 = 1
            (7 << 29) | (load << 28) | (1 << 24) | (1 << 13) | (base << 8) | (1 << 7) | reg
        };
        let program = vec![
            ldi(1, 0x100),
            alu(0, 2, 1, 5),
            burst(0, 2, 1),
            burst(1, 3, 1),
            alu(2, 4, 3, 0x10),
        ];
        let mut pru = Pru::new(program);
        let mut mem = Sparse(BTreeMap::new());
        pru.run_to(5, &mut mem).unwrap();
        assert_eq!(
            (pru.regs[2], pru.regs[3], pru.regs[4]),
            (0x105, 0x105, 0xF5)
        );
        assert_eq!(mem.0.get(&0x100), Some(&0x05));
        assert_eq!(mem.0.get(&0x101), Some(&0x01));
    }

    #[test]
    fn a_call_keeps_the_return_address_and_halt_stays() {
        // jal r30.w0, 2 ; halt ; jmp r30.w0
        let jal = (1 << 29) | (1 << 25) | (1 << 24) | (2 << 8) | 0x9E;
        let halt = (1 << 29) | (5 << 25);
        let ret = (1 << 29) | (0x9E << 16);
        let mut pru = Pru::new(vec![jal, halt, ret]);
        let mut mem = Sparse(BTreeMap::new());
        pru.step(&mut mem).unwrap();
        assert_eq!((pru.pc, pru.regs[30]), (2, 1));
        pru.step(&mut mem).unwrap();
        assert_eq!(pru.pc, 1);
        pru.step(&mut mem).unwrap();
        assert_eq!(pru.pc, 1);
    }

    #[test]
    fn a_byte_field_writes_only_its_byte_and_unknown_words_are_errors() {
        let mut pru = Pru::new(vec![(1 << 29) | (2 << 25) | (1 << 24) | (0xAB << 8) | 0x21]);
        pru.regs[1] = 0x1122_3344;
        let mut mem = Sparse(BTreeMap::new());
        pru.step(&mut mem).unwrap();
        assert_eq!(pru.regs[1], 0x1122_AB44);
        assert!(Pru::new(vec![5 << 29]).step(&mut mem).is_err());
        assert!(Pru::new(Vec::new()).step(&mut mem).is_err());
    }
}
