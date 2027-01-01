# Farfisa tab law: the ARM sends the registration to the processor

- **Checked:** 2026-12-25
- **Sources (local, never committed):** OS v1.66 and v1.68 update files; the ARM booted in the unicorn harness with a program in its store (`tools/arm_bulk_tables.py capture --eeprom`); ARM routine `0xC022C6A8` (capstone); initialiser `0xC002C5BC`; factory bank v1.66; the LLE (`lle_engine_run`, `--keep-boot-ports`).
- **Question:** why does the native Farfisa differ by up to +13 dB from the LLE, and what does the firmware do with the registration?

## 1. Causes

| # | Cause | Tag |
|---|---|---|
| 1 | The default Farfisa source is `Legacy`, which has no level law ([organ-level-per-engine](organ-level-per-engine.md) finding 3) | code |
| 2 | The processor stage (`--farfisa-processor on`) runs on the DM image of the model 2 install, captured with the default program. The program's registration never reached it | code |
| 3 | The ARM turns the nine drawbar fields into 21 words of the processor `0x122B85` on recall and on edits | VERIFIED (run) |

This closes the open item of [organ-farfisa-register-words](organ-farfisa-register-words.md) (the writer of those words was not located).

## 2. The law (layer A words)

`t1..t9` are the nine drawbar fields as switches, on at position 4 or more (position 3 is off).

| Words | Value |
|---|---|
| `0xC2C2C` (lattice flag) | 1 when `t6` or `t8`, else 0 |
| `0xC2C36/38/3C` | one of four filter rows, chosen by (`t2` or `t3` or `t7`, `t1`) |
| `0xC2CC6..C9` | one of four coefficient sets, chosen by (`t7`, `t3`) |
| `0xC2CCE..D3` (tab weights) | 0.75 or 0 for: any of `t1 t2 t3 t7`; `t2`; `t4`; `t5`; `t6` or `t8`; `t9` |
| `0xC2D5A / 5B / 5E` | group gain `g(n)` when (`t1` or `t2`) / (`t3..t6`) / (`t7` or `t8`), else 0; `n` counts the first five weights |
| `0xC2D76..79` | one of two coefficient sets, chosen by `t6` or `t8` |

The filter rows and `g(n)` are an 18 word block of the code image; the coefficient sets are written to RAM by a static initialiser from its own literals. The engine reads both from the user's OS update file (`organ/farfisa_tabs.rs`); no value is stored (D128).

VERIFIED: the Rust law over those tables gives the ARM's words bit for bit for 14 booted programs (no tab, all tabs, each tab alone, positions 3 and 4, two tabs): `the_law_reproduces_the_captured_arm_words`, fingerprint printed by `tools/arm_farfisa_tabs.py`. Offsets for v1.66 and v1.68; the tables are identical in both. ASSUMED: the routine itself is unchanged in v1.68 (not booted here).

## 3. Against the LLE

Organ only, effects off, note 60, velocity 100, `--organ-level chain`; level is the held RMS (87.5 to 237.5 ms) of native minus the LLE **in DAC terms** (host WAV + 6.02 dB, [lle-amp-stage](lle-amp-stage.md) addendum 19), colour as in [organ-dry-gap-by-model](organ-dry-gap-by-model.md). EMPIRICAL (run, the two factory Farfisa programs that sound).

**Corrected 2026-12-26:** this table first gave the level against the host WAV without the 6.02 dB, so every level read 6 dB better than it is (the processor stage with the tab law was not at -0.0 / +1.9 dB but at -6.0 / -4.1). Colour and the before / after differences were right. Section 5 closes most of that gap.

| Native render | Farfisa II level / colour | Tiny Transistor level / colour |
|---|---|---|
| default source | +7.2 / 17.1 | +7.9 / 21.6 |
| processor stage before the tab law | -11.3 / 5.4 | -12.4 / 6.4 |
| with the tab law | -6.0 / 3.5 | -4.1 / 2.1 |
| and the open swell word and the ninth tab's weight (section 5) | **-1.3 / 1.4** | **+0.0 / 2.1** |

## 5. The swell word and the fourth key weight (2026-12-26)

The whole processor window of the LLE during a held note was compared with the native image (`lle_engine_run --probe`, two programs).

| Word | Finding | Tag |
|---|---|---|
| `0xC2C40` | the swell word of the processor: 1.5 with CC 4 = 127; the install image holds `1.5 * swell_word(100)` bit for bit, so the stage played 4.15 dB under an open pedal | VERIFIED (bits, run) |
| `0x95FE4 + key + 0x135` | a key holds `1/48` here too, not only at `+0, +0x62, +0xD0`; it is the sum of the ninth tab, silent in the install registration. The record of that sum ends at key 90; the ARM stops at key 89 (next row) | VERIFIED (run, note 60) |
| `+0xD0`, `+0x135` on high keys | one key held: the ARM writes `+0xD0` up to key 96 (not 97) and `+0x135` up to key 89 (not 90), each one word short of its sum's record; the stage does the same | VERIFIED (run, keys 60, 89, 90, 96, 97, 2026-12-26) |
| Weight with more keys | every held weight is lowered: `1/48`, `1/56`, `1/64`, `1/72` for 1 to 4 keys; ported since from the ARM ([organ-farfisa-key-count](organ-farfisa-key-count.md)) | EMPIRICAL (run) |
| `0xC2C45`, `0xC2D5D` | the second lane's gain and bias, not set natively. The stage takes the first lane only, and with both set the second equals it, so nothing changes | EMPIRICAL (run) |

## 4. Reproduce

```bash
ns4 store-program "Farfisa II.ns4p" s0.ns4p --drawbars 8,0,0,0,0,0,0,0,0
# EEPROM image: arm_program_load.build_image(eeprom.bin, s0.ns4p)
uv run --with unicorn --with capstone python tools/arm_bulk_tables.py capture \
    target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --out s0 --eeprom s0.bin
python tools/arm_farfisa_tabs.py a0/boot_log.jsonl a8/boot_log.jsonl s0/boot_log.jsonl ...
NS4_WAVE_TABLES=<update file> cargo test --release -p nord-core --lib farfisa_tabs
```

## Implications

- `--farfisa-processor on --tone-source farfisa --organ-level chain` is the firmware path of the Farfisa. It stays opt-in: it is not real time under the 0.8 ms budget ([organ-farfisa-bass](organ-farfisa-bass.md) s18, s28).
- The default `Legacy` Farfisa is unchanged. A bus gain cannot close its gap: the colour differs too.

## Follow-ups

1. Residual -1.3 dB on Farfisa II and the colour of both.
2. Layer B words (the other slots of the same routine) are not written: the engine has one Farfisa stage per layer object and it holds the layer A addresses, which is what the processor reads here.
3. Making the stage the default Farfisa needs the owner and a CPU budget.
