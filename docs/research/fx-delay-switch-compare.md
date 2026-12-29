# The four delay switches on the same input as the LLE

- **Checked date:** 2026-12-28
- **Sources (local, never committed):** OS v1.66 images and factory bank; 50 factory programs with the delay on and one sounding source (the `dly` rows of [data/fx-same-input-2026-12-26.csv](data/fx-same-input-2026-12-26.csv)), rendered on the oracle with `lle_full_census.py` (`NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1 NS4_LLE_FW_ROUTING=1`, 100 runs, 0 failed), then `lle_fx_same_input.py` with `--census-csv` for the level offsets. Numbers only (D20, D128).
- **Question:** which of `delay_line`, `delay_analog_fw`, `delay_fb_flam`, `delay_ping_pong_analog` brings the native delay closer to the firmware?

Every number is **EMPIRICAL**. Gaps are native minus oracle; limits are level 3 dB, colour 4 dB, tail 10 dB, width 10 dB.

## 1. Result

"Changed" counts the programs whose gaps move. The gap columns are the mean absolute gap over those programs, default to switch.

| Switch | Changed | Within limits (of the changed) | Level dB | Colour dB | Tail dB | Width dB |
|---|---:|---|---|---|---|---|
| `delay_line` | 20 | 17 to 16 | 1.36 to 1.35 | 1.14 to 1.12 | 1.15 to 0.99 | 2.23 to 1.93 |
| `delay_line` + `delay_bus_scale` | 20 | 17 to 16 | 1.14 to 1.13 | 1.29 to 1.28 | 1.68 to 1.47 | 2.50 to 2.21 |
| `delay_analog_fw` (with or without the bus scale) | 11 | 8 to 8 | 1.35 to 1.35 | 1.94 to 1.94 | 3.04 to 3.01 | 1.71 to 1.72 |
| `delay_ping_pong_analog` | 1 | 1 to 1 | 0.40 to 0.40 | 1.70 to 1.70 | 0.20 to 0.60 | 4.60 to 1.00 |
| `delay_analog_fw` + `delay_ping_pong_analog` | 11 | 8 to 8 | 1.35 to 1.34 | 1.94 to 1.93 | 3.04 to 3.03 | 1.71 to 1.39 |
| `delay_fb_flam` | 4 | 2 to 3 | 1.25 to 1.35 | 2.42 to 2.00 | 1.10 to 0.75 | 10.90 to 2.27 |

The bus scale rows of `delay_line` differ in their base columns because the medians are over the programs each run changes.

- `delay_line`: tail closer on 7 programs and farther on 10. `Statement Syn Bs` gains most (score 0.49 to 0.06).
- `FLAM`: `Taped Wurly` width gap -24.1 to -0.6 dB, `Scream Lead AT` -14.0 to 1.7. `LoFi Piano` gets slightly worse (score 0.98 to 1.11).
- Delay rows of one program carry its whole effect chain, so the gaps left are not all the delay's.

## 2. Guard programs and factory renders

| Switch | Of the 24 guard programs, renders that change |
|---|---:|
| `delay_line` | 5 (`80s Sci-Fi`, `Filter Bank Ld`, `Horizon Whl`, `Sidechain Whl II`, `Vintage Vox J3`) |
| `delay_analog_fw` | 2 (`Filter Bank Ld`, `Vintage Vox J3`) |
| `delay_ping_pong_analog` | 0 |
| `delay_fb_flam` | 0 |

`ns4 render-patch --notes 48,60,67 --frames 144000 --hold 96000`, byte comparison. The hardware scores were not recomputed: the video could not be downloaded in that session.

`FLAM` over the 384 factory programs (`optin_sweep`): 10 renders change, 1 by more than 0.5 dB RMS (`LoFi Piano`, -1.48 dB); no new clip, silence, NaN or panic.

Golden render (release, `NS4_GOLDEN_EXACT=1`): only the `fx` segment changes with `FLAM` on by default (rms 0.202511 to 0.199418 with the update file, 0.210223 to 0.207677 without).

## Implications

- `FLAM` becomes the default ([D1993](../decisions/D1993-delay-flam-firmware-stage-default.md)).
- `delay_line` and the Analog switches stay opt-in.

## Follow-ups

1. A hardware recording of one short note with `FLAM` (OQ92).
2. `delay_line`: score the 5 guard programs against the video.
