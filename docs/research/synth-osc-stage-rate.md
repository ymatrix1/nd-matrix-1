# 9 to 18 kHz: the native saw, pulse and triangle are darker than the firmware's

- **Checked:** 2026-12-26, OS v1.66, release build.
- **Sources (local, never committed):** OS v1.66 images; the factory bank; `lle_census_native` and `lle_engine_run` through `tools/lle_full_census.py` (effects off, velocity 100). Bare oscillator programs: the factory `Smooth Lead` with layer A set to PURE sine, triangle, saw or square, filter, unison, vibrato, LFO, glide and oscillator envelope off (`ns4 convert`, not committed). Data (program names and derived numbers only): [data/synth-osc-stage-rate-probes.csv](data/synth-osc-stage-rate-probes.csv) (sections 2, 3 and 5), [data/synth-osc-stage-rate.csv](data/synth-osc-stage-rate.csv) (section 4).
- **Question:** [native-vs-lle-full-sound](native-vs-lle-full-sound.md) section 8 and [lle-air-decimation](lle-air-decimation.md) leave a synth 9 to 18 kHz gap unattributed. Which side is wrong?

Tags follow `.agents/rules/provenance-in-code.md`. Every number is **EMPIRICAL**: one run of each.

## 1. Answer

For the saw, the PURE pulse and the PURE triangle, the native side. The firmware saw helper takes an increment `i`: its wrap step is `i` wide each side and its level fades from a knee at `i = 0.115`. The port (`SawModel::FirmwareSy`) gives it `f / F` (cycles per SY frame, `F` = 43,402 Hz). The LLE behaves as `f / 2F` (cycles per stage sample). The native step is then twice as wide in Hz and the knee sits at 5 kHz instead of 10 kHz.

## 2. One oscillator, note 60, harmonics in dB relative to the first

```bash
cargo build --release -p nord-core --bin ns4 -p nord-tools --bin lle_census_native --bin lle_engine_run
uv run python tools/synth_osc_stage_rate.py probe --base SMOOTH.ns4p --lle-dir DIR --work W --out docs/research/data/synth-osc-stage-rate-probes.csv
```

`SMOOTH.ns4p` is the factory program `Smooth Lead`, `DIR` the image directory of [native-vs-lle-full-sound](native-vs-lle-full-sound.md) section 6. The table is that CSV with each harmonic less `h1_dbfs`.

| Harmonic (kHz) | Ideal saw | LLE | Native default | Native `--synth-osc-stage-rate` |
|---|---:|---:|---:|---:|
| 9 (2.4) | -19.1 | -19.1 | -19.4 | -19.1 |
| 19 (5.0) | -25.6 | -25.9 | -27.1 | -26.0 |
| 35 (9.2) | -30.9 | -32.2 | -36.4 | -32.2 |
| 49 (12.8) | -33.8 | -36.4 | -45.4 | -36.5 |
| 61 (16.0) | -35.7 | -39.7 | -55.7 | -39.9 |
| 65 (17.0) | -36.3 | -40.9 | -60.2 | -41.1 |

The square moves the same way, and the triangle: LLE -76.4 at harmonic 61, default -98.1, switch -76.6. Over 9 to 18 kHz against the total (`air_db`) the switch is within 0.2 dB of the LLE for saw, square and triangle; the default is 6.9, 6.8 and 7.2 dB under. The sine does not change at this note.

The LLE's extra droop against the ideal saw (-1.3 at 9.2 kHz, -4.0 at 16, -4.6 at 17) is that of the two increment step at `i = f / 2F`, whose response is `sinc^2(2 f / 2F)`: -1.3, -4.1 and -4.6 dB.

## 3. High notes (saw, layer octave +1)

First harmonic, level against the same side at note 60 (cases `saw96` to `saw120`):

| Fundamental (kHz) | LLE | Default | Switch |
|---|---:|---:|---:|
| 2.1 | 0.0 | -0.2 | 0.0 |
| 5.6 | -0.5 | -3.0 | -0.5 |
| 6.6 | -0.7 | -6.3 | -0.7 |
| 8.4 | -1.1 | -14.3 | -1.1 |

The LLE shows no fade up to 8.4 kHz. The second and third harmonics below 17 kHz, relative to the first, agree with the switch within 0.2 dB.

## 4. The 26 factory programs of [lle-air-decimation](lle-air-decimation.md)

Native minus LLE, 9 to 18 kHz against the total, 50 to 380 ms. `W1` and `W2` are the work directories of `tools/lle_full_census.py run --only-file` and of `lle_census_native` with the same events, `--only-file` and the switch; the oracle renders of `W1` are copied into `W2`.

```bash
uv run python tools/synth_osc_stage_rate.py air --default W1 --switch W2 --out air.csv
```

| | Default | Switch |
|---|---:|---:|
| Median gap | -5.4 dB | -3.9 dB |
| Median absolute gap | 6.6 dB | 5.3 dB |
| Programs closer / further by over 0.5 dB | | 8 / 1 |

Third octave colour of the same programs (`tools/lle_census_metrics.py measure`): 4 closer by over 0.5 dB, none further. The one further in the air band is `Replica Lead` (-1.4 to +5.3 dB). 12 of the 26 move and 14 do not. Some that move stay far off (`Big Synth Whl` -106.6 to -101.7 dB against the LLE's -44.5, `Detuned Fanfare` -61.8 to -56.7 against -41.9); `Broken Chip` and `Trumpet Synth` do not move. What is left in all four is not attributed.

[PR 1743](https://github.com/ymatrix1/nd-matrix-1/pull/1743) changes the same band by default and was not merged when this was measured: whichever of the two merges second should run this table again.

## 5. The rest of the old figure

- Samples: the 22 dB was the oracle dropping voice frames; after that fix native is 6 dB over, not under ([native-vs-lle-full-sound](native-vs-lle-full-sound.md) section 8). Not re-measured.
- Organ: -10.5 dB on the 7 programs with audible air, not looked at here.

## 6. Also seen

The bare PURE sine and triangle are 8 dB louder against the saw natively than in the LLE (LLE: sine +3.9, triangle +2.1 dB against the saw, as the ideal waves). That is the oscillator level rows, not this switch ([synth-census-1224-regressions](synth-census-1224-regressions.md)).

## 7. What else the switch touches

- `SuperSaw` plays the same saw model, so its step and knee move too. Not measured.
- The PURE sine takes the stage increment, so its fade knee moves up. No change at note 60; not measured higher.

## 8. Aliasing

`off_series_db` is the power further than 30 Hz from every harmonic, against the total.

| Saw at | Default | Switch | LLE |
|---|---:|---:|---:|
| 262 Hz | -61.0 | -48.4 | -37.2 |
| 2.1 kHz | -44.8 | -30.4 | -28.3 |
| 8.4 kHz | -33.9 | -19.9 | -19.7 |

The half width step aliases more than the default and no more than the LLE. EMPIRICAL (one run). What the instrument's converter does with it is not known: judge this before any default flip.

## Implications

- Opt-in: `--synth-osc-stage-rate` (`SynthLayer::fw_osc_stage_rate`). The default is unchanged (D22); making it the default brightens every saw and pulse program and is the owner's decision.

## Follow-ups

- The SHAPE, SYNC, SUB, SUPER and FM stages also take an increment: check which one each gets, one wave at a time.
- A hardware recording of a high bare saw would settle the knee on the instrument.
