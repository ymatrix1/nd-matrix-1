# Delay words that follow the feedback effect type

- **Checked:** 2026-12-29, OS v1.66.
- **Sources (local, never committed):** the v1.66 ARM images in the harness with the stage install rig (`tools/fx_enable.py`). Only derived laws and residuals are committed. Follows [fx-delay-feedback-effect](fx-delay-feedback-effect.md) and [fx-delay-feedback-words](fx-delay-feedback-words.md).
- **Question:** `kDlyFbFxType` also changes words of the delay itself (`c[-0xB]`, `c[-0xA]`; `FLAM` changes `c[-0x1A]`). What are the laws?

## 1. Filter corners

The effect limits the corners of the `kDlyFbkFilt` all-passes: the high-pass is the higher of the filter's corner and the effect's, the low-pass the lower. Hz in the table of [fx-delay-feedback-words](fx-delay-feedback-words.md) s3; the units run at twice the rate that table was read at, so the firmware's corners are twice these.

| `kDlyFbFxType` | high-pass at least, fb 0 .. 127 | low-pass at most, fb 0 .. 127 |
|---|---|---|
| 2, 3 `ENS` | 15 | 3750 |
| 6 `CHOR` | 15 | 2500 |
| 7 `CHOR` variation | 15 .. 62.5 | 2500 |
| 11 `SPACE` variation | none | 4000 .. 5000 |
| 0, 1, 4, 5 (`VIBE`), 8, 9 (`FLAM`), 10 (`SPACE`) | none | none |

Synth, piano and organ units write the same corners. VERIFIED (run): all-pass words within 1.2e-7 absolute. On synth units that is at most 3 ulp; the `SPACE` variation on piano and organ units reads 18 ulp where its low-pass pole is near zero (6.9e-8).

## 2. `FLAM` left feedback

`c[-0x1A] = fb^(1 + D / T)`, `c[-0x19] = fb`, with `fb = kDlyFbkAmt / 127`, `T` the delay time and `D` = 1,797 frames at 43,402.34 Hz (41.40 ms; variation 3,594, 82.81 ms), the offset of the stage behind the delay ([fx-delay-flam](fx-delay-flam.md)). So the left channel, which comes `D` later, loses level over time as the right one does. Checked at `T` = 20, 250 and 1500 ms. The ping-pong matrix does not change with any type. VERIFIED (run).

## 3. Port

Opt-in `FirmwareFx::delay_fb_type_words` (`--fx-delay-fb-type-words`), `fx/fw_delay_fb_type.rs`:

- The limits act on the `delay_fb_filter` all-passes (the default). With `--legacy-delay-fb-filter` the engine filter runs and they do nothing.
- The `FLAM` law acts on the straight delay on every chain, organ included (the ARM writes the word there too; the organ unit installs no `FLAM` stage).
- `T` is the engine's delay time (tempo sync included), ASSUMED for tempo sync: the word was captured with a free running time only.
- Off by default: turning it on by default needs the D22 guard, which runs on the owner's PC.

## 4. Factory effect

`program_sweep` over the 384 factory programs (2 s each), switch off and on. EMPIRICAL (one run each, native only, no hardware).

| Programs whose render changes | Over 0.5 dB RMS | Largest RMS change | New NaN, inf, clipping, clamps or silence |
|---|---|---|---|
| 31 of 384 | 1 (`Widthh`) | 0.55 dB | none |

## Implications

- No hardware recording. The words are what the ARM writes; how they sound on the instrument is not checked.

## Follow-ups

1. D22 guard on the owner's PC, then the default.
2. Organ unit: the second stage the organ delay installs for these types is not ported (the engine effect runs).

## Reproduce

```bash
uv run --with unicorn python -I tools/fx_delay_fb_type_words.py target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache target/settled.snap
cargo test -p nord-core --lib fw_delay_fb_type
```
