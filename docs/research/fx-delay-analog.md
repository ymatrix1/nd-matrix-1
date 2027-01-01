# Delay Analog mode (`kDlyMode`)

- **Checked:** 2026-12-22
- **Sources (local, never committed):** OS v1.66 ARM images in the harness with the stage install rig (`tools/fx_enable.py`), the FX core 1 flat SRAM image. Only derived numbers are committed. Builds on [fx-routine-models](fx-routine-models.md) s3, [fx-delay-time](fx-delay-time.md) and [synth-knob-laws](synth-knob-laws.md) s2.
- **Question:** what does the firmware do differently in Analog mode? The engine used `tanh(1.15 x)` on the feedback and an 80 ms time slew, both ASSUMED.

## 1. The words the mode writes

`kDlyMode` is read as a Q16.16 cell. A capture that feeds the plain integer 1 sees Digital mode and reports no difference. Switching a delay unit to Analog writes:

| Words | Digital | Analog, synth | Analog, piano | Analog, organ |
|---|---|---|---|---|
| `c[5]` waveshaper mix | 0 | 1.0 | 1.0 | 1.0 |
| `c[-1] c[0]` damping `b0 b1` | 1, 0 | 0.152520 | 0.271128 | 0.5 |
| `c[1]` damping pole `a` | 0 | 0.694960 | 0.457742 | 0 |
| Unit sample rate | | 2`F` = 86,805 Hz | `F` | `F` |
| Cutoff at the unit's rate | none | 4.92 kHz | 4.92 kHz | 10.85 kHz |
| `c[0x19]` time pole | (crossfade) | not in the context | not in the context | 0.999693 (75 ms) |

VERIFIED (run): the unit sample rates are those of [fx-unit-rates](fx-unit-rates.md) (`tools/fx_delay_unit_rate.py`). Corrected 2026-12-22: earlier versions converted synth words at `F` and piano and organ words at `F`/2, which put every cutoff an octave low and doubled the organ glide.

VERIFIED (run): `python tools/fx_delay_analog.py words`. The damping words do not change with `kDlyRateClkDiv`, `kDlyMix`, `kDlyFbkAmt`, `kDlyFbkFilt` or `kDlyFbkPingPong`. A mode change on a live delay also fades the stage out (`-0.005` in the stage record) before the words are posted.

## 2. The shaper law

`line = 3.56506 * P(clip(0.3 v, 0.99993))`. `P` is the 1025 entry table at `c[6]`. It is a smooth curve: a degree 7 polynomial matches every entry to 1.7e-6.

```
P(x) = 0.919995 x - 0.172017 x^2 - 0.092643 x^3 + 0.010366 x^4 + 0.011907 x^5 - 0.000015 x^6 - 0.000925 x^7
```

- VERIFIED (fitted law): `python tools/fx_delay_analog.py check core1_sram.bin`.
- Small-signal gain `0.3 * 0.92 * 3.56506 = 0.984`. The negative side is nearly linear down to `-3.3` (`P(-1) = -1`); the positive side bends (`P(1) = 0.677`). So it adds even harmonics, unlike the engine's symmetric `tanh`.

## 3. Where each piece sits in the routine

| Piece | Place | Effect |
|---|---|---|
| Shaper | on every sample written into the line, after the level ratio | accumulates with each repeat |
| Damping low-pass | on the taps to the output; the feedback sends use the raw taps | colours the wet signal once, not cumulatively |
| `kDlyFbkFilt` all-passes | on the sends, always | block the DC of the asymmetric curve |

## 4. Engine

`FirmwareFx::delay_analog_fw` (on by default since [D2150](../decisions/D2150-delay-line-and-analog-mode-defaults.md), `--legacy-delay-analog`) in `fx/fw_delay_analog.rs` replaces the `tanh` and the 80 ms slew when the program's delay mode is Analog. It keeps the cutoffs in Hz and the time constant in seconds at any host rate. The engine picks the cutoff from the chain's engine type.

- **ASSUMED** (approved by the owner, D2150): the engine sample scale is the FX bus scale (sets how hard the shaper is driven; sizes in [fx-delay-bus-and-colour](fx-delay-bus-and-colour.md)). The piano and synth units glide with 94.3 ms (PRU0, [fx-delay-pru](fx-delay-pru.md)); the organ unit with 75 ms.
- 46 factory programs use Analog mode ([fx-native-census](fx-native-census.md)).

## 5. Against the LLE, the delay alone on the same input

`tools/lle_delay_analog.py` (2026-12-30, OS v1.66). 47 factory programs have an Analog delay in a layer that sounds. The 20 with one sounding source are compared: the LLE's effects-off audio goes through the native rack with only the delay on, against the LLE's delay-only render, 1.25 s, sample aligned. Numbers: [fx-delay-analog-lle.csv](data/fx-delay-analog-lle.csv) (residual power over LLE power, dB; gaps native minus LLE). Every number is **EMPIRICAL**.

| State | Residual, median dB | Better / worse than the engine model (0.5 dB) |
|---|---:|---|
| Engine model (the default) | -21.0 | |
| Firmware model, engine ping-pong cross-feed | -21.1 | 5 / 0 |
| Firmware model and firmware ping-pong matrix (`--fx-delay-analog` now) | -23.8 | 10 / 0 |

**Why programs were far.** An Analog ping-pong delay still used the engine's cross-feed: the matrix was kept opt-in because the old model's `tanh` drive had no known place in the crossed loop. The firmware model has no such drive (the shaper sits on the line write), so the matrix applies. `Resonant Peaks` -8.3 to -27.6 dB, `Lush 12db Pad` -10.2 to -30.0, `Allround Lead` -21.9 to -33.2.

**What is still far, and is not the Analog model.**

| Program | Residual dB | Cause (checked by a one-off run of the same program with one setting changed) |
|---|---:|---|
| `Clean Marimba AT` | 2.3 | delay feedback effect (type 5): with type 0 it is -30.6 |
| `Stereo AnaStr II` | 1.6 | feedback effect (type 4): -31.6 with type 0 |
| `Vintage Vox J3` (organ) | 1.4 | feedback effect (type 8): -18.4 with type 0; tail -15 and width -28 dB are its |
| `Texas Nights J3`, `Sync Pulse Whl` | -2.1, -4.0 | feedback effects (types 6, 3): -25.8 and -26.5 with type 0 |
| `Widthh` | -1.8 | not the delay: the native rack also differs from its input with the delay **off** (the LLE's does not) |

The feedback effects have their own ports ([fx-delay-ens](fx-delay-ens.md), [fx-delay-vibe](fx-delay-vibe.md), [fx-delay-chorus](fx-delay-chorus.md), [fx-delay-space](fx-delay-space.md), [fx-delay-flam](fx-delay-flam.md)); their LFO start is not aligned by this method, so a waveform residual alone does not show a fault in them. Level and tail of the listed synth and piano programs are within 2.1 dB.

**The one program that reads worse in the full-sound comparison.** With the delay share of the whole program (wet minus dry, all 47 programs), only `Vintage Vox J3` moves the wrong way: tail share -13.9 to -15.0 dB (summed excess +0.13, under the census threshold of 0.3), on a tail under -60 dBFS. It is its feedback effect: with type 0 the firmware model is closer than the engine one (-18.4 against -18.2 dB, tail -0.3 against +0.6 dB).

**The input scale.** `--fx-delay-bus-scale` on top changes the 20 renders by -61 dB or less, so the ASSUMED scale of section 4 barely shapes the sound at factory levels. The engine `tanh` carries the same assumption. It is still unproven; the owner approved it for the default (D2150, 2027-01-01).

**Factory sweep.** See [D2119](../decisions/D2119-firmware-analog-delay-stays-opt-in.md).

## Implications

- Digital mode writes identity damping (`b0 = 1`, `b1 = a = 0`), which leaves the filter state at zero, so the port clears it there.
- `check` tests the law of `tools/fx_delay_analog.py`; `test_the_rust_port_ships_the_same_law` ties the Rust constants to it.

- Corrects the reading of [fx-delay-line](fx-delay-line.md) s1: the shaper and damping words are inert only in Digital mode.
- Other captures of boolean or small-range `Edt_Effects` ids that fed plain integers may be blind in the same way ([synth-knob-laws](synth-knob-laws.md) s2).

## Follow-ups

1. Measure the FX bus scale at the delay input; it sets the saturation level.
3. The delay feedback effects on the same programs (s5): align their LFOs, then judge them; the organ unit first (bean `ns4-7wqd`).
2. Answered: the PRU0 program ([fx-delay-pru](fx-delay-pru.md)).
