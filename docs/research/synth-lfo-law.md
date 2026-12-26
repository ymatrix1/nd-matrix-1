# Synth LFO: waves, S&H and Master Clock division

Checked: 2026-12-23 (OS v1.66).

Sources: PNO core 1 pass (`sharc-pass`), ORG core 2 LFO pass (`sharc-org`, `sharc-disasm`), ARM harness edits of `kLFORateClkDiv` and `kLFOClkEnable`, tool `tools/synth_lfo_law.py`.

Question: what waves, S&H values and clock divisions does the Synth LFO produce?

## 1. Path

| Stage | Where | Words |
|---|---|---|
| Phase accumulator | PNO core 1 | `acc += DM(0xB00F8)` once per pass; `DM(0xB00FE)` |
| Phase sent to core 2 | PNO core 1 | `phase = DM(source) * DM(0xB010A)` mod 2^32, source `DM(0xB00F2)` |
| S&H | PNO core 1 | on each fall of `int32(phase + 0x80000000)`: `state = state * 0x0BB38435 + 0x3619636B` |
| Wave | ORG core 2 | routine pointer `DM(0xC13A6)`, record per LFO |
| Smoother | ORG core 2 | `y = x + c (y - x)`, `c = 0x3F7DA3C2` |

The S&H generator is the noise stage's. The three layers start from `0x1267`, `0x1269` and `0x126B` (image words `DM(0xB0110)`, `0xB0112`, `0xB0114`), so their first draws give `0x8A9F4EBE`, `0xA2065728` and `0xB96D5F92` (`tools/synth_lfo_law.py dsp`, six lanes before and after one pass).

## 2. Waves (VERIFIED, 7 phases each, worst error 6e-8)

`signed(p)` is the phase word as `int32` times 2^-31.

| `kLFOWave` | Routine | Output | From phase 0 |
|---|---|---|---|
| 0 | `0x12538C` | `2 abs(signed(p + 2^30)) - 1` | 0, rising |
| 1 | `0x12539E` | `-signed(p + 2^31)` | +1, falling |
| 2 | `0x1253A7` | `signed(p + 2^31)` | -1, rising |
| 3 | `0x1253AE` | `signed(p) - signed(p + 2^31)` | +1 first half |
| 4 | `0x1253BA` | `signed(state)` | held value |

The engine's saws and square already match. Its triangle starts at -1 (a quarter cycle apart) and its S&H is a sine hash.

The generator model matches 600 oracle passes at three increments and multipliers, 0 mismatches.

## 3. Rate and Master Clock

| `kLFOClkEnable` | Source word | Multiplier |
|---|---|---|
| off | own accumulator `0xB00FE` | 1 |
| on | master clock phase `0xB016C` | by division |

Free rate: the ARM increment word gives `f = word * 21,701.17 / 2^32` Hz, which reproduces the displayed table (1.2, 8.2, 523 Hz). No change to the engine.

Sync (VERIFIED, all 128 rate values): division `n = floor(17 raw / 128)`, multiplier

```text
2 3 4 6 8 12 16 24 32 48 64 96 128 192 256 384 512
```

The ARM's label array for these is `4/1, 4/1T, 2/1, 2/1T, 1/1, 1/1T, 1/2, 1/2T, 1/4, 1/4T, 1/8, 1/8T, 1/16, 1/16T, 1/32, 1/32T, 1/64`. The ratios equal the multiplier ratios, so one cycle is `32 / M` quarter-note beats. The unit 32 is inferred from those labels (ASSUMED): the clock phase word was not timed.

## 4. Phase reset (VERIFIED, ARM run)

`tools/arm_lfo_reset.py`, factory `12dB Sweep`:

| Event | Phase words written |
|---|---|
| Key on, key off | none |
| Program change, also to the program already loaded | `0x40000000` to the accumulator of layers A, B and C |

Each layer has two accumulators (`0xB00FE`, `0xB00FF` for A, then B and C two words on). A program change after keys had been played wrote the second set, one without keys the first. ASSUMED reading: the lanes of a seamless program change, so release tails keep their old LFO. The engine has one phase per layer and restarts it on every load.

```bash
C=target/fw_unpacked
```

```bash
uv run --with unicorn python tools/arm_lfo_reset.py $C/bank0_CODE.bin $C/bank0_SRAM.bin --eeprom target/oled/eeprom.bin --program "target/programs/Program/Bank A/12dB Sweep.ns4p"
```

On the full emulated machine (2026-12-26, `lle_golden --scenario pno-key`, "Smooth Lead", `NS4_LLE_KEYS="60:100:2000:3000,60:100:4000:5000,60:100:6000:7000"`) PNO core 1 receives its phase words `0x40000000` and its rate words at boot only: the three note-ons after it write nothing to the LFO words (VERIFIED, run).

## 5. Implications

- The engine needs a switch for the triangle phase, the S&H values, the smoother and the program's clock sync (`--synth-fw-lfo-gen`).
- The arpeggiator's ten-entry division list does not cover the LFO.

## 6. Follow-ups

- The second lane of each layer's generator (image words `0x1268`, `0x126A`, `0x126C`) is not used by the engine; which voices read it is open.
- The engine keeps one LFO phase per layer: release tails over a program change follow the new phase.
- A hardware recording would confirm the absolute phase and the clock unit.
