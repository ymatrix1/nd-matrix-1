# Farfisa key weights against the number of held keys

- **Checked:** 2026-12-29
- **Sources (local, never committed):** OS v1.66 `bank0_CODE` / `bank0_SRAM` in the unicorn harness with the factory program `Tiny Transistor` in the store record, `tools/arm_farfisa_keys.py`; the same program rendered with `ns4 render-patch`.
- **Question:** the opt-in Farfisa processor gives every held key the weight `1/48`. The LLE lowers it with more keys ([organ-farfisa-tab-law](organ-farfisa-tab-law.md) section 5). What does the ARM write?

## 1. Law

| Word (PNO core 1) | With `n` keys held | Tag |
|---|---|---|
| each held key's weight (all its sums) | `floor(2^23 / (48 + 8 (n - 1))) * 2^-23` | VERIFIED: exact for `n` = 1..63 |
| bias `0xC2D58`, `59`, `5C` | one key word `* n * weight(n) / weight(1)` | VERIFIED: within 1.2e-4 for `n` = 1..63 |

- A key-up rewrites the remaining keys for `n - 1` and clears the released key.
- Keys `24..89`, one semitone apart, 63 held: every weight word exact on the way down and up. At the 64th key the words leave the law; the cause was not traced (ASSUMED in the engine).
- Two layers (`--two-layers`: layer A copied into layer B, both enabled, 18 keys): each layer's words follow the law with that layer's count, not the sum of both. Layer B's words are `0x2F0` (weights) and `0x44` (bias) behind those of layer A. VERIFIED with the same keys on both layers.
- One case differs, in the ninth-tab sum only (`+ 0x135`): a key above 89 goes down while many keys are held near the top, and the ARM writes none of that sum's words, which keep the previous count (one key fewer). Held sets that did it: `78..89` or more from the top, and every third key from 36 to 87. Sets that did not: `82..89`, `54..71`, `60..77`, `36..53`, `36..45` with `82..89`. The rule was not found; the engine applies the law (ASSUMED).
- Not seen on the other models: a Pipe2 program (`Cathedral Pipes`) keeps the first key's word `0.030764` while the second and third go down, and a B3 program writes other words. Those paths were not changed.

```bash
C=target/fw_unpacked
T='uv run --with unicorn --with capstone python tools/arm_farfisa_keys.py'
$T $C/bank0_CODE.bin $C/bank0_SRAM.bin --eeprom target/oled/eeprom.bin "Tiny Transistor.ns4p" --start 24 --step 1 --keys 63
$T $C/bank0_CODE.bin $C/bank0_SRAM.bin --eeprom target/oled/eeprom.bin "Tiny Transistor.ns4p" --two-layers
```

## 2. Effect on the opt-in stage

`Tiny Transistor`, `--farfisa-processor on --tone-source farfisa`, velocity 100, held RMS.

| Keys | Before, dB | After, dB |
|---|---:|---:|
| 1 | -19.77 | -19.77 |
| 4 | -17.68 | -19.21 |
| 8 | -16.66 | -18.16 |

The chord goldens of the oracle (weights fixed at `1/48`) still match within 0.004 dB per line once scaled by the law.

CPU, `ns4 bench --scenario organ-farfisa`, one pinned core of a shared cloud host, 5 interleaved runs: p50 1.254 to 1.280 ms before, 1.280 to 1.299 ms after. Over the 0.8 ms budget both ways.

## Implications

- The stage now follows the ARM with chords. It stays opt-in (CPU).
- The count is per layer, as in the engine.

## Follow-ups

1. A key with crossfade gain 0 still counts as held in the engine; whether the ARM counts it was not tested.
2. The words from the 64th held key.
3. What decides whether the ninth-tab sum is rewritten after a key above 89.
