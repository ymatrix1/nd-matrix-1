# What OS v1.66 gives CP15 and its translation table (`ns4-lla3`)

- **Checked:** 2026-12-27
- **Sources (local, never committed):** OS v1.66 `bank0_CODE.bin`, `bank0_SRAM.bin`; public ARM926EJ-S TRM (`DDI 0198E`) for CP15 and descriptor layouts.
- **Question:** Are the three layout tags of the CPU model (`cpu/arm.rs`, `cpu/mod.rs`, `mem.rs`) confirmed or harmless, given what the firmware does?

Tags follow `.agents/rules/provenance-in-code.md`. Check: `NS4_LLE_DIR=<images> cargo test --release -p nord-lle --test arm_mmu_map -- --nocapture` (passes with the factory EEPROM and with a B3 program).

## 1. CP15

| Register | Firmware use | Tag |
|---|---|---|
| c0 (ID, cache type) | never read: no `MRC p15,0,Rd,c0,c0,0` or `,1` word in the image | VERIFIED (test) |
| c1 control | read, set M, A, C, W and I, written back | VERIFIED (disassembly, local) |
| c2 translation table base | `0x80008000` | VERIFIED (the walk of that address matches, test) |
| c3 domain access | domain 0 = client, so page permissions apply | VERIFIED (disassembly, local) |
| c7, c8 | cache and TLB maintenance | VERIFIED (disassembly, local) |

## 2. Translation table after the boot

Every range has `AP = 3` (read and write in every mode). The rest has `AP = 0`, which with `S = R = 0` is a fault. ARMv5 has no execute-never bit.

| Base | Length | Block |
|---|---|---|
| `0x01C00000` | 4 MiB | on-chip peripherals |
| `0x60000000` | 32 KiB | EMIFA CS2 |
| `0x62000000` | 32 KiB | EMIFA CS3 |
| `0x68000000` | 4 KiB | EMIFA registers |
| `0x80000000` | 128 KiB | on-chip SRAM |
| `0xB0000000` | 4 KiB | EMIFB registers |
| `0xC0000000` | 32 MiB | SDRAM |
| `0xFFFEE000` | 16 KiB | AINTC, then the vectors |

VERIFIED (`machine/mmu_map.rs`, the test walks the table the firmware built).

## 3. What the harness touches outside it

The harness maps any page on first access. After a boot and one second with a key, every page it holds lies in the table above or in a region the harness creates itself (null guard, stack, SRAM premap, the `operator new` heap at `0x90000000`, fake comm objects, the top of the vector page). So no access of the firmware needed the permissive mapping in this run. EMPIRICAL (one run of 24,000 ticks, one key).

## Implications

- `mem.rs`: "all pages readable, writable, executable" holds inside the mapped ranges; outside them it stays an assumption that this run did not exercise.
- `cpu/`: the ID and cache type values cannot change a run.
- The firmware turns alignment checking on (c1 bit A). The interpreter does not fault on an unaligned access. ASSUMED that no path does one; not checked here.
- The harness skips the MMU enable (`mmu_enable_mcr` stub), so nothing here changes behaviour.

## Follow-ups

1. An alignment fault counter in the interpreter, to check the assumption above.
2. Repeat on OS v1.68.
