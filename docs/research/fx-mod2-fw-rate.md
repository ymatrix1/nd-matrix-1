# Mod 2 at the DSP frame rate

Checked date: 2026-12-23
Sources: `crates/nord-core/src/fx/fw_mod2_rate.rs`, `fw_rate_match.rs`, the Mod 2 stages and their golden tests, [fx-native-census](fx-native-census.md)
Question: how far is the response of the ported Mod 2 stages from the firmware's in Hz, and can it be removed without changing the default?

## 1. Cause

The chain runs at 48 kHz (D329). The Mod 2 stages rescale their delays and LFO increments to that rate, but not the filter, all-pass and smoothing words, which are meant for `F` = 43,402.34 Hz. Their corners therefore sit 48,000 / `F` = 1.106 times high. `SPIN` also keeps its delay words unscaled (its delay list in `FwLawStage` is empty), so its taps are 1.106 times short.

## 2. Switch

`FirmwareFx::mod2_fw_rate` (only read with `mod2`; opt-in when this note was written, default since D1467, `--legacy-mod2-fw-rate` opts out) builds the stages for `F` and runs them behind the converter the amp already uses. Every word then runs as the firmware holds it. The stages at `F` are the ones their golden tests compare with the SHARC routines word for word.

## 3. Measured

Static settings (rate 0), 11 sine frequencies from 100 Hz to 10 kHz, gain at 48 kHz minus gain of the stage run at `F`, same frequency in Hz:

| Type (`kFx2Type`, amount) | Largest error without the switch | With the switch |
|---|---|---|
| `PHAS 0` (0, 0) | 9.0 dB at 200 Hz (notch) | 0.02 dB |
| `VIBE` (6, 0 and 64) | 0.58 dB | 0.00 dB |
| `CHOR var` (5, 102) | 0.16 dB | 0.02 dB |

The test `fx::fw_mod2_rate::tests::at_48_khz_the_response_in_hertz_is_the_one_at_the_frame_rate` holds four of these points (switch: under 0.1 dB; without: over 5 dB).

## 4. Cost

| Item | Value |
|---|---|
| Extra latency on a layer with Mod 2 on | 36 frames at 48 kHz (0.75 ms); other layers are not delayed |
| Path | The whole layer signal, dry part included, passes the converter (band limited near 20 kHz) |
| Memory | One converter per chain, built with the chain; no allocation on the audio path |
| CPU | Not measured |

## Implications

- 183 factory programs select a Mod 2 type ([fx-native-census](fx-native-census.md)). The error is largest near deep notches; for `VIBE` and `CHOR` at these points it stays under 0.6 dB.
- The default was unchanged by this note; D1467 made the switch the default later (`--legacy-mod2-fw-rate` opts out).

## Follow-ups

1. A hardware recording of `PHAS 0` would show whether the notch sits where the switch puts it.
2. Flip decision: taken in D1467.
