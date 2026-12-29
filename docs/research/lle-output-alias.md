# The LLE host output folds the FX core's top octave into the audio band

- **Checked:** 2026-12-27, OS v1.66, release builds, Linux x86_64, `main` at `a2d52f47`.
- **Sources (local, never committed):** `Nord Stage 4 Factory Restore RevK v1.66.ns4b` (`TapePiano AT`, bank C), v1.66 chip images, `lle_engine_run` in the census configuration (`tools/lle_full_census.py`, dry variant), `--probe`, `--rwatch`, `--wwatch`, `tools/synth_filter_t3.py`, `sharc-disasm` on the PNO core 2 image; one scratch build that printed the stored values (not committed).
- **Question:** why does the LLE play the LP+HP stage at cutoff 0 as a flat gain, when its frame holds resonance position 127.999 (bean `ns4-g18t`)?

## Result

The stage runs as modelled. The flat response is made after the FX core, by the harness.

| Step (white noise, synth filter type 3, cutoff 0, RES 127) | Filtered over `--ablate filter`, dB | How |
|---|---|---|
| Stage `0x1257B2` on PNO core 2, its own input and output samples | the notch: chip and bit-exact model agree within 0.1 dB at 10 frequencies (-67 dB at the deepest) | VERIFIED (run): stored values against `tools/synth_filter_t3.py` on the same input |
| PNO core 2 transmit half, all 4 frames of a tone pass (`2F`) | -42 dB to -31 dB up to 0.1 of `2F`, -9 dB near `F` | EMPIRICAL (run) |
| The same words, every second one, unfiltered | -13 to -11 dB, flat | EMPIRICAL (arithmetic on the run) |
| Host WAV, default | -12.5 to -11.8 dB, flat | EMPIRICAL (run) |
| Host WAV, `NS4_LLE_OUTPUT_AA=1` | -41 dB at 0.9 to 4 kHz, -26 dB at 8 to 14 kHz | EMPIRICAL (run) |
| Native core, same program and windows | -72 dB at 0.9 to 2 kHz, -35 dB at 8 to 14 kHz | EMPIRICAL (run) |

The stage is not the only reader of the earlier rows: the amp stage runs a table shaper on the record after it (`0x127CE9`). The transmit half is measured behind it.

## Cause

At the firmware FX pass rate the FX core 1 makes 4 frames a pass at `2F`, and `halve_output` (`runner/audio_bus_node.rs`, ASSUMED) keeps every second one ([fx-synth-input-rate](fx-synth-input-rate.md) s4). Everything between `F / 2` and `F` folds to `F - f`. White noise through a notch keeps most of its power up there, so the fold fills the notch with a flat floor at the level of the total power.

The hardware sends the DAC all 4 frames. A recording at about the frame rate does not hold what is above half of it.

## Opt-in

`NS4_LLE_OUTPUT_AA=1` low passes the 4 frames before the step (`runner/output_aa.rs`, 95 taps, flat within 0.01 dB to 0.21 of `2F`, -70 dB from 0.29). The filter is ASSUMED: it stands for the band limit of a capture, not for a firmware or converter filter. It adds 47 samples at `2F` (0.54 ms) of delay. Default off, so every existing digest and pin stays.

## Implications

- A census colour or level gap on a program with strong content above 21.7 kHz at the voice (noise, SUPER and saw waves high up, resonant tops) may be the LLE's. Rerun it with the switch before tracing the native side.
- `TapePiano AT` (C) and layer C of `Favorite Video` (B) are such programs.
- The flat floor is not a finding about the stage: nothing is to be ported from it.

## Follow-ups

1. Run the factory census with the switch on and compare (bean `ns4-g18t`).
2. A capture above 16 kHz of the instrument would confirm the output rate (`halve_output` note).
