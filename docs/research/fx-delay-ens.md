# Delay feedback effect `ENS`: the Mod 2 ensemble on the delay output

- **Checked:** 2026-12-23
- **Sources (local, never committed):** OS v1.66 ARM images in the harness with the stage install rig (`tools/fx_enable.py`), the FX core 1 and core 2 flat SRAM images and boot words, the `sharc-fxlive` oracle, the in-repo VISA listing (`sharc-disasm`). Only offsets, derived words and counts are committed. Follows [fx-delay-feedback-effect](fx-delay-feedback-effect.md).
- **Question:** what does the feedback effect `ENS` (`kDlyFbFxType` 2, 3) compute, and on what signal?

## 1. The routine is the Mod 2 ensemble

The delay unit installs `0x1243EF` (core 1) as the second stage record. Its two entries (the routine and the ring clear, 371 parcels) equal the Mod 2 `ENS` (`0x123A7B`, core 2) in every 16-bit parcel but one: `0x1243FC`, the table address (`0xC0C74` instead of `0xC0BD4`). The two tables hold the same 1,025 words. `tools/fx_delay_ens.py code` checks both. VERIFIED. So the port of [fx-mod2-types](fx-mod2-types.md) (`fx/fw_ens.rs`, verified against the oracle) computes this stage.

## 2. The words are Mod 2 words

The ARM writes six context words: `c[-6]`, `c[-3]`, `c[2]`, `c[3]`, `c[4]`, `c[16]`. They equal the words of the Mod 2 `ENS` (`kFx2Type` 8) **of the same unit** with:

| `kDlyFbFxType` | `kFx2Rate` | `kFx2Amt` at `kDlyFbkAmt` `fb` |
|---|---|---|
| 2 | 64 | `32 - ceil(22 fb / 127)` |
| 3 (variation) | 96 | `60 - ceil(30 fb / 127)` |

`kDlyMix` changes none of them. `tools/fx_delay_ens.py words`: all 128 feedback values, both types, a synth unit (0) and a piano unit (4), 3,072 words, 0 differences. VERIFIED.

On a piano unit every word is the amount law at that amount `A`. On a synth unit `c[-3]` is the law at `A` and the depth words `c[2..4]` are the law at `2 A`. Each tap is `(c[6] - modulation) c[2..4]`, so the depth words scale the whole delay, and the doubled depth at the doubled [unit rate](fx-unit-rates.md) gives the same times. The same holds for the Mod 2 `ENS` at these amounts, so the piano words that the Mod 2 port uses on synth layers give the right times there.

## 3. The signal it processes

Both records name the delay's buffer, so the stage takes dry plus repeats and writes the ensemble over them: the **dry note** goes through it too, once, outside the feedback loop. With the two records chained, the output differs from the delay without a feedback effect (0.16 on a note of peak 0.09 to 0.12, so the stage runs) and a delay dry gain of 0 silences it (`tools/fx_delay_ens.py wiring`, both types, live oracle). VERIFIED (run). **ASSUMED** on hardware: no recording confirms it.

## 4. Port

Opt-in `FirmwareFx::delay_fb_ens` (`--fx-delay-fb-ens`), `fx/fw_delay_ens.rs`: the law stage of Mod 2 type 8 on the delay output with the words of s2, one call per 2 frames ([fx-mod-call-rate](fx-mod-call-rate.md)), 2 frames of latency. The depth words follow the chain rate, up to 0.816 so the longest tap stays in the 256 frame ring (only near 192 kHz, ASSUMED). The engine's own `ENS` on the repeats, inside the loop (ASSUMED), stays the default. Factory use: `ENS` 2 programs, variation 4 ([data/fx-usage-census.csv](data/fx-usage-census.csv)).

Limits: organ layers keep the engine path; the delay words that change with the type are opt-in ([fx-delay-fb-type-words](fx-delay-fb-type-words.md)).

## Default (D1592, 2026-12-26)

The port is on by default; `--legacy-delay-fb-ens` opts out. The firmware check was run again that day and passed. Sections above that call it opt-in describe the state before. The hardware question (is the dry note processed?) stays open.

## Implications

- All five delay feedback effects now have an opt-in port, and all of them process the dry signal. One hardware recording of a short note would confirm or reject that for the five at once.

## Follow-ups

1. Hardware recording: one short note, delay mix low, feedback effect on. Is the first, dry note modulated?

## Reproduce

```bash
cargo build --release -p nord-sharc
python tools/fx_delay_ens.py code
uv run --with unicorn python -I tools/fx_delay_ens.py words target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache target/settled.snap --unit 0
uv run --with unicorn --with numpy python -I tools/fx_delay_ens.py wiring target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache target/settled.snap
cargo test -p nord-core --lib fw_delay_ens
```
