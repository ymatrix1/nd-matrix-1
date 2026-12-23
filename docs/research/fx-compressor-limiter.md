# The compressor's second detector: the port writes a threshold the firmware never writes

- **Checked:** 2026-12-23
- **Sources (local, never committed):** OS v1.66 FX core 1 flat SRAM image (`tools/ns4_dsp_ldr.py --sram`), ARM boot capture `target/bulk/` (`tools/arm_bulk_tables.py capture`), SHARC oracle `sharc-fxlive`, `fx_live_native comp`, `tools/fx_compressor_row.py`.
- **Question:** is `c[-0x18]`, which the port fills with the `kCmpAmt` threshold, a right-channel copy the hardware also has?

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. Answer

No. The routine `0x120630` runs two detectors on the **same linked peak**. Each SIMD element has its own release, attack, threshold and slope, and the larger reduction wins. Element 2 has attack 1.0, release 0.04, slope 1.0 and threshold `c[-0x18]`.

| Fact | Tag |
|---|---|
| The image word `c[-0x18]` is `0.0` in the FX compressor rows (0 dBFS) | VERIFIED (read from the image) |
| The ARM writes no word there: a `kCmpAmt` move writes `c[-0x1C]` and `c[-0x1B]` only, and the boot log has no write at `-0x18` | VERIFIED (`tools/fx_compressor_row.py scan`) |
| With `0.0` left in place the native port nulls the oracle at -98 to -108 dB | VERIFIED (section 2) |
| No other DSP code writes the word when the effect is enabled | ASSUMED (none known) |

So in the firmware element 2 is a peak limiter at 0 dBFS. The port's write turns it into a second limiter at the `kCmpAmt` threshold, with an instant attack. D187's oracle null could not see this, because `oracle_words` copied the port's word into the oracle.

## 2. Oracle

`python tools/fx_compressor_row.py chain <FX>/core1_sram.bin target/bulk/fx_core1.script --limiter port|image --amounts 32 64 95 127`, 1 s of enveloped noise, lag -4 frames, level difference 0.0 dB in every firmware-row case.

| `kCmpAmt` | null, port word on both sides | null, image word on both sides |
|---|---|---|
| 32 | -108.2 dB | -108.3 dB |
| 64 | -104.9 dB | -100.7 dB |
| 95 | -108.3 dB | -100.2 dB |
| 127 | -101.9 dB | -98.1 dB |

## 3. What it changes

Settled output, constant peak, `kCmpAmt` 95 (the firmware default), native port:

| Input | port word (default today) | image word (hardware) |
|---|---|---|
| -18 dBFS | -14.0 dBFS | -12.1 dBFS |
| -6 dBFS | -14.0 dBFS | -8.8 dBFS |

Checked by `fx/tests_fw_comp_limiter.rs`. The default is also history dependent today: a chain built with the compressor on gets the port's word, one that switches it on later keeps the image value.

## Implications

- Opt-in `FirmwareFx::compressor_limiter` / `--fx-compressor-limiter` keeps `c[-0x18]` at `0.0`, whatever the order of switching on.
- The default does not move (D22): programs with the compressor on get louder with the switch, so it needs before / after numbers and the owner's approval.

## Follow-ups

1. 384-program before / after with the switch, then ask the owner about the default.
2. The master compressor row was not checked (it is not wired).
3. A hardware clip with an audible layer compressor would settle the level by ear.
