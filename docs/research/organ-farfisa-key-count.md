# Farfisa key weights against the number of held keys

- **Checked:** 2026-12-29
- **Sources (local, never committed):** OS v1.66 `bank0_CODE` / `bank0_SRAM` in the unicorn harness with the factory program `Tiny Transistor` in the store record, `tools/arm_farfisa_keys.py`; the same program rendered with `ns4 render-patch`.
- **Question:** the opt-in Farfisa processor gives every held key the weight `1/48`. The LLE lowers it with more keys ([organ-farfisa-tab-law](organ-farfisa-tab-law.md) section 5). What does the ARM write?

## 1. Law

| Word (PNO core 1) | With `n` keys held | Tag |
|---|---|---|
| each held key's weight (all its sums) | `floor(2^23 / (48 + 8 (n - 1))) * 2^-23` | VERIFIED: exact for `n` = 1..18 |
| bias `0xC2D58`, `59`, `5C` | one key word `* n * weight(n) / weight(1)` | VERIFIED: within 4e-5 for `n` = 1..18 |

- A key-up rewrites the remaining keys for `n - 1` and clears the released key.
- Above 18 keys the first three sums and the bias still follow the law at the newest key, but the ninth-tab sum (`+ 0x135`) of the held keys keeps an older count, on the way down too. Same words with 150 and 900 ticks per event. The cause was not traced; the engine extends the law (ASSUMED).
- Velocity 30 and 100 give the same words.
- The ARM spreads the rewrite over some ticks; the engine writes it at once (ASSUMED).
- Not seen on the other models: a Pipe2 program (`Cathedral Pipes`) keeps the first key's word `0.030764` while the second and third go down, and a B3 program writes other words. Those paths were not changed.

```bash
C=target/fw_unpacked
uv run --with unicorn --with capstone python tools/arm_farfisa_keys.py $C/bank0_CODE.bin $C/bank0_SRAM.bin \
    --eeprom target/oled/eeprom.bin "Tiny Transistor.ns4p"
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
- Whether the hardware counts keys per layer or per section was not tested: the engine counts per layer.

## Follow-ups

1. Two Farfisa layers at once.
2. A key with crossfade gain 0 still counts as held in the engine; whether the ARM counts it was not tested.
3. The ninth-tab sum above 18 keys.
