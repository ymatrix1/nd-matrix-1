# Vox key timeline: the ARM work time, and what 3 / 17 / 47 are

- **Checked:** 2026-12-23
- **Sources (local, never committed):** OS v1.66 `bank0_CODE.bin` and `bank0_SRAM.bin` in the unicorn harness (`arm_zone_capture` rig, Vox model, keys sent as UART2 MIDI), `tools/arm_vox_timing.py`.
- **Question:** [arm-tick-timers](arm-tick-timers.md) s5 left open whether the ARM finishes the Vox key-down work inside the 3 tick delay, so that 3 / 17 / 47 might be lower bounds.

Tags follow `.agents/rules/provenance-in-code.md`. Counts only; no firmware bytes.

## 1. Answer

| Item | Result | Status |
|---|---|---|
| ARM work | 3,037 instructions from the MIDI parser picking a key up to the first weight message (key-up 3,035). At 19,000 cycles a tick (456 MHz) the ARM is not the limit | VERIFIED (counts), ASSUMED (clock and cycles per instruction) |
| What 3 / 17 / 47 are | one arrival phase against two free-running polls, not three delays counted from the key. Group 1 is sent inline by the key handler and waits only for the MIDI parser (every 4 ticks). Groups 2 and 3 leave on a per-engine weight drain every 30 ticks | VERIFIED (run) |
| Group 1 over all arrival phases | 1 to 4 ticks, 15 phases each | VERIFIED (60 phase sweep) |
| Group 2 minus group 1 | 0 to 28 ticks in even steps, mean 14 | VERIFIED (same) |
| Group 3 minus group 2 | 30 ticks in every phase | VERIFIED (same) |
| Key-down against key-up | the same distribution; the engine's 1 / 7 / 37 is another phase sample (first gap 6 against a mean of 14) | VERIFIED (same) |

The engine key-down values (D131) are the mean-phase case: the two key-down gaps equal the mean and the common offset is within a tick of the mean parser wait. The key-up values 1 / 7 / 37 are not: their first gap is 6 ticks against a mean of 14. No default changes.

## 2. Mechanism

The whole key path (MIDI parser `0x800015A8`, note post `0xC0085630`, Vox key handler `0xC0225D78`, stagger `0xC0225590`, first port store) runs inside the timer interrupt handler `0x800007D8`. The drain `0xC022430C` sits in a second periodic list of 5 entries, served by the timer interrupt, one examined every 2 ticks ([arm-tick-timers](arm-tick-timers.md) s3.1); its nominal period is 24, so it runs every 30 ticks, independent of the keys. This is the free-running drain that [organ-vox-queue](organ-vox-queue.md) had as ASSUMED.

## 3. Cost

| Case (instructions from parser pickup) | Count | Status |
|---|---|---|
| Group 1, one key, one Vox organ | 3,037 | VERIFIED |
| Group 1 of the last of 10 simultaneous keys | 45,494 (key-up 49,375) | VERIFIED |
| Timer handler with no key, dual Vox | median 347, maximum under 3,000 | VERIFIED |
| Drain slip with 10 keys | 2 nested ticks at 19,000 instructions a tick | EMPIRICAL (the harness does not model interrupt masking) |

A single key would need more than 25 cycles per instruction to miss the next parser run.

## Reproduce

```bash
C=target/fw_unpacked
uv run --with unicorn --with capstone python tools/arm_vox_timing.py sweep $C/bank0_CODE.bin $C/bank0_SRAM.bin --cache target/keydown.snap
uv run --with unicorn --with capstone python tools/arm_vox_timing.py profile $C/bank0_CODE.bin $C/bank0_SRAM.bin --cache target/keydown.snap
uv run --with unicorn --with capstone python tools/arm_vox_timing.py profile $C/bank0_CODE.bin $C/bank0_SRAM.bin --cache target/keydown.snap --keys 10
uv run --with unicorn --with capstone python tools/arm_vox_timing.py idle $C/bank0_CODE.bin $C/bank0_SRAM.bin --cache target/keydown.snap --layers 0 1 --organs 0 1
uv run --with unicorn --with capstone python tools/arm_vox_timing.py lists $C/bank0_CODE.bin $C/bank0_SRAM.bin --cache target/keydown.snap
```

## Implications

- The tick counts of the engine timeline are not lower bounds; they are one phase of a jittering process.
- On hardware, repeated presses of one Vox note should move the 8' and 4' onsets by up to 1.25 ms against the 16' onset (ASSUMED audible only in a recording).

## Follow-ups

1. If per-press jitter is ever wanted: align the later groups of `--vox-key-queue on` to a free-running 30 tick grid.
2. Real clock, cycles per instruction, DSP port wait states and the keybed path need hardware.
