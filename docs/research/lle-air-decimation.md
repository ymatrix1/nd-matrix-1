# The LLE's 2:1 steps do not make its 9 to 18 kHz synth excess

- **Checked:** 2026-12-26, `origin/main` `3c810c43`, OS v1.66, release build.
- **Sources (local, never committed):** the factory bank and the OS images; `lle_census_native`, `lle_engine_run` with the options of `tools/lle_full_census.py` (effects off, note 60, velocity 100). Data (numbers and program names only, D20, D128): [lle-air-fold.csv](data/lle-air-fold.csv).
- **Question:** [native-vs-lle-full-sound](native-vs-lle-full-sound.md) section 8 leaves synth programs that agree below 9 kHz short natively from 9 to 18 kHz, and names the LLE's unfiltered 2:1 step (**ASSUMED**, `fw_route::voice::halve_rate`, `audio_bus_node::halve_output`) as something that folds 25 to 34 kHz into this band. How much does it fold?

Every number is **EMPIRICAL**: one run of each. The oracle is not the instrument.

## 1. Answer

At most 1.0 dB on one program, under 0.1 dB on the other 25. The excess is already in the 86.8 kHz stream the FX core writes. The step is not the cause.

## 2. Programs and measures

The 26 factory synth programs with a section 8 oracle air band above -60 dB and `dry_colour9` under 8 dB.

| Measure | Definition |
|---|---|
| Fold bound | FX core 1 output before `halve_output` at `NS4_LLE_FX_FW_RATE=1` (86,804.68 Hz): `10 log10(1 + P(25.4 to 34.4 kHz) / P(9 to 18 kHz))`, 50 to 380 ms. The first band is the one that folds onto the second |
| Air | power from 9 to 18 kHz against 30 Hz to half the rate, host WAV, 50 to 380 ms. The window differs from section 8, so the values do not match it one to one |

The stream was written out by a temporary, uncommitted print in `audio_bus_node.rs` before `halve_output`.

## 3. Results

| Quantity | Value |
|---|---|
| Fold bound, median / maximum | 0.00 / 0.98 dB (`Leaky Stabs II`; next 0.09 dB) |
| Native minus LLE air, median: default rate / firmware rate | -5.4 / -5.5 dB |
| Largest change of one program's LLE air between the two rates | 0.12 dB |
| Programs with native short by over 1 dB / over by over 1 dB | 20 / 4 |

The default rate halves the FX inputs and the firmware rate halves the output instead, so the input step does not matter either.

## 4. Not covered

- The DSP code's own voice render at 86.8 kHz is the firmware's and is not questioned here.
- Whether the converter after the FX core filters, and what it does with 86.8 kHz frames, is not in the images.
- Organ and sample programs.

## Implications

Look for the synth excess in the sources (native oscillators and filters against the firmware voice code, bean `ns4-fsy1`), not in the harness's 2:1 steps.

## Follow-ups

- Compare one bare oscillator, per waveform, native against the LLE voice stream above 9 kHz.
- Done 2026-12-26: [synth-osc-stage-rate](synth-osc-stage-rate.md). The native saw, pulse and triangle take twice the firmware's increment (opt-in fix).
