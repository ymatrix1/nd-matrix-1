# Research: ARM0 superblock gates G0 and G1

- **Checked:** 2026-12-26
- **Sources (local, never committed):** OS v1.66 and v1.68 updates unpacked as in `AGENTS.md` "Local reference data"; a blank 256 KB EEPROM (all `0xFF`) instead of the factory one. Host: 4 cores, shared cloud container.
- **Question:** what do the G0 counters say, and are the tiers bit exact on the real firmware (gate G1 of [arm0-superblocks](../specs/arm0-superblocks.md))?

## 1. G0 counters (bean `ns4-arm-sb`)

```bash
cargo run --release -p nord-tools --bin arm-sb-bench -- \
    target/fw_unpacked168/bank0_CODE.bin target/fw_unpacked168/bank0_SRAM.bin blank_eeprom.bin [--time]
```

| Quantity | v1.66 | v1.68 | Tag |
|---|---|---|---|
| (a) probe share, idle and key phases, 1 ms framing | 92.7 to 93.1 % | 92.6 to 93.2 % | VERIFIED (deterministic counters) |
| (a) probe share, load phase | 23.9 % | 23.7 % | VERIFIED |
| (b) fixed tick cost, idle and key phases, 1 ms framing (`--time`) | 47 to 64 us | 46 to 49 us | EMPIRICAL, indicative: host load not below 25 % |
| (c) executed instructions per tick at 24 kHz, idle and key phases | 3,428 to 3,467 | 3,421 to 3,468 | VERIFIED |
| (d) Thumb share, every phase and framing | 0.00 % | 0.00 % | VERIFIED |
| (d) plain-step share (hooked pages included) | 1.4 to 2.0 % | 2.3 to 7.4 % | VERIFIED |
| (e) budget calibration | no delay loop reference; the firmware clocks give at most 19,000 instructions per 24 kHz tick ([arm-tick-budget](arm-tick-budget.md)) | same | ASSUMED (CPI 1) |

Reading by the rules of the gate: the probe share is above 30 %, so idle v2 stage 1 is the first thing to switch on. Thumb is below 3 %, so no Thumb front end. This note switches nothing on.

## 2. G1 exactness

| Layer | Gate asks | Result | Tag |
|---|---|---|---|
| L0 per uop | 1 M words per family | `NS4_FUZZ_CASES=3000`: 1,002,000 words for each instruction family through lowering and executor against `Cpu::step`, plus the executor suites; 0 divergences | VERIFIED |
| L1 programs | 2,000 | 3,000 random programs on T0, T1, traces and the driver; 0 divergences | VERIFIED |
| L2 golden firmware | 100/150/200/300/456 k, every tick, T2 on, `hot = 0`, cap 3, off, idle v2 | 1,900 ticks per budget, state hash, instruction count and message digest of every tick equal the interpreter on v1.66 and v1.68 | VERIFIED |
| L3 lockstep | clean over boot and 6 phases | boot to the main loop on both versions (515.8 M instructions each), then 1,900 ticks at each of the five budgets per version (up to 866 M each), in chunks of at most 100,000; 0 divergences | VERIFIED |
| L5 mutants | kill rate 95 % | the registry test runs every owner suite, each of which asserts that each of its mutants is killed: 200 of 200 on the tier 2 code. The 76 native (tier 3) mutants need `--features sb-native` and were not run | VERIFIED (tier 2) |

```bash
NS4_FUZZ_CASES=3000 cargo test --release -p nord-arm --lib sb:: -- --skip firmware_gates
NS4_SB_GATE=1 cargo test --release -p nord-arm --lib sb::firmware_gates -- --nocapture   # several hours
NS4_SB_GATE=1 NS4_SB_L3_BUDGET=456000 cargo test --release -p nord-arm --lib \
    sb::firmware_gates::lockstep_is_clean_over_the_real_firmware -- --nocapture            # one budget
```

`NS4_ARM_CODE_168` / `NS4_ARM_SRAM_168` (or `_166`) point at `bank0_CODE.bin` / `bank0_SRAM.bin`.

One failure appeared at 1 M words and not at the CI bound: `ldrb r0, [pc, #-6]` reads a byte of its own word. The trace folds it, the comparator kept the interpreter's load in the log. Registers and flags agreed. It was a fault of the comparator, fixed with a test (`a_literal_inside_the_instruction_itself_is_a_folded_load`).

## 3. Limits

- L4 (`validate.rs`, random states per new trace) is not built; gate G1 does not ask for it.
- The tick runs of L2 are whole ticks without idle skipping, and the phases send notes with a blank EEPROM. They load no program, so SRAM overlays of a program change are not covered.
- Tier 3 (native) is not covered by L2 and L3.
- The counters of the L2 run show heavy trace turnover: most built traces are dropped again (page invalidation). That is a speed question for gate G2, not an exactness one.

## Implications

- Tier 2 and idle v2 meet the exactness gate on the paths above. Gates G2 to G5 are speed gates and have not run. No tier is made the default.

## Follow-ups

1. Switch idle v2 on where the ARM0 runtime ticks (G0 rule), with its own A/B.
2. Find why traces are dropped so often before the G2 A/B.
