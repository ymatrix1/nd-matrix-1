# The loop length of the synth and organ delay routines

- **Checked date:** 2026-12-24
- **Sources:** `sharc-fx` runs of `0x1208AF` (FX core 1 image) and `0x1208D9` (PNO image, core 1) through `tools/fx_delay_loop_lag.py`; [fx-delay-routine-null](fx-delay-routine-null.md) (piano); [fx-delay-line](fx-delay-line.md) s5 (the write of the sends).
- **Question:** like the piano routine, do the synth and organ routines send back the taps of an earlier block (OQ97)?

## 1. Method

Three calls on silent input, straight feedback words `ll = rr = 1`, the ring filled for the first call only. The only signal is that call's taps. The tool reports how many blocks later the same words reach the send buffer.

## 2. Result (VERIFIED, oracle)

| Routine | Blocks a call | Sends carry the taps of | Extra loop length |
|---|---|---|---|
| `0x1208D9` organ | 1 | the previous block (the previous call) | 2 frames at `F` |
| `0x1208AF` synth | 2 | the previous block (block 1 sends block 0 of the same call) | 2 frames at `2F` |

The sends are then written one call later, as on the piano unit ([fx-delay-line](fx-delay-line.md) s5), which the tap distance absorbs: the first echo is not late.

## 3. Full LLE check (VERIFIED, `lle_golden`, `NS4_LLE_FX_FW_RATE=1`)

`tools/lle_delay_loop_lag.py` (tests `tools/tests/test_lle_delay_loop_lag.py`) verifies both units on the ARM-booted LLE at the firmware FX pass rate:

| Unit | Program | Routine / chip | Probe | Result |
|---|---|---|---|---|
| Organ | `Vintage Vox J3` | `0x1208D9` on `pno1` (`0xC2F5A`) | 1-frame send impulse, identity all-passes (`a1 = a2 = 1.0`), no shaper, `tap = 40` | `wr0 = 220`, `first_gap = 41`, `repeat_gaps = [43, 43, 43]`, **`extra_frames = [2, 2, 2]`** |
| Organ | `Vintage Vox J3` | `0x1208D9` on `pno1` (`0xC2F5A`) | same, `tap = 80` | `wr0 = 220`, `first_gap = 81`, `repeat_gaps = [83, 83]`, **`extra_frames = [2, 2]`** |
| Synth | `B3 Jazz Split` | `0x1208AF` on `fx1` (`0xB63FE`) | 1-call packed tap in PRU0 RX buffers (`0xC0270` / `0xB00F0`), straight fb `1.0` | output block 0 lit, send buffer block 1 lit: **1 block (2 frames at `2F`)** |

Both units add exactly two frames of their own rate per repeat on the running LLE (46.08 us at `F` for organ, 23.04 us at `2F` for synth).

## 4. 17-clip guard (before vs after flipping default)

`tools/synth_validate.py` (`docs/research/data/synth_validation.json`), `strip+st+tbl` vs `legacy`, before and after flipping `delay_loop_latency_units` on:

- All 17 clips: mean score gain `3.00 -> 3.00`, clips better `13 -> 13`, 1 over the bar (`sci_fi_80s:rms_db -0.2 -> +7.8`, pre-existing).
- Holdout 11 clips: mean score gain `3.34 -> 3.34`, clips better `9 -> 9`, 0 over the bar (`pass`).
- Changed rows on `strip+st+tbl`: `sci_fi_80s` score `1.25 -> 1.27` (`+0.02`, presence `-1.48`, RMS `+7.78`), `horizon_whl` score `2.39 -> 2.38` (`-0.01`, presence `-1.51 -> -1.50`, RMS `-0.34`).
- Changed rows on `legacy`: `sci_fi_80s` score `2.26 -> 2.23` (`-0.03`), `filter_bank` score `3.88 -> 3.89` (`+0.01`).

## Implications

`delay_loop_latency_units` is **on by default** ([D2028](../decisions/D2028-delay-loop-latency-units-default.md), superseding D1522); `--legacy-delay-loop-latency-units` (also covered by `--legacy-fx-ports` and `--legacy-all`) opts out, and `--fx-delay-loop-latency-units` stays accepted. `--fx-delay-loop-latency` stays piano only. Very low audible effect (up to 0.06 dB across 86 of 384 programs). The history read is at least one host frame: below a 43,403 Hz host rate the synth unit's lag is one host frame instead of 2 / 86,805 s (31 instead of 23 microseconds at 32 kHz).

## Follow-ups

- Neither routine is nulled as a whole against the engine, unlike the piano one.
- No hardware recording.
