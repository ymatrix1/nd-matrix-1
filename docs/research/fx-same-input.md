# The same signal through the oracle and native FX chains

- **Checked:** 2026-12-22 (branch from `main` at `7ae089b7`; tables identical to the run at `cad33ed4`), OS v1.66, release build.
- **Sources (local, never committed):** the oracle renders of [native-vs-lle-full-sound](native-vs-lle-full-sound.md); `fx_same_input`, `tools/lle_fx_same_input.py`. Data (numbers and program names only, D20, D128): [fx-same-input.csv](data/fx-same-input.csv) (default at the time of D1208, clean drive on; the three D1314 FX switches were still off), [fx-same-input-tanh-drive.csv](data/fx-same-input-tanh-drive.csv) (`--fx-on no_clean_drive`, the default before it).
- **Question:** given an identical input, where do the native effects differ from the firmware's?

Every number is **EMPIRICAL**.

**Read section 6 first:** the oracle runs the FX core units at half the firmware call rate, so the gaps of EQ, modulation and time based effects below are not evidence against the native port.

## 1. Method

| Item | Value |
|---|---|
| Input | the oracle's effects-off audio of a program |
| Native side | that program's rack and mix (`Stage4Engine::render_layer_input`), after 1 s of silence |
| Compared with | the oracle's effects-on audio of the same program |
| Programs | those with one sounding source and effects (156 with a sounding oracle) |
| Level into the rack | oracle level plus 10.55 dB (piano 8.5 dB), the census medians (**ASSUMED**), over the measured gain of the dry rack and mix |
| Limits | level 3 dB, colour 4 dB, tail 10 dB, width 10 dB (as in the census) |

This removes the source differences. It does not remove the oracle's limits: the piano tap, and the level assumption for units that clip or compress.

## 2. Default chain

Run on `main` with the delay feedback filter on by default (D1152).

| Engine | Programs | Within limits | Level dB | Colour dB | Tail dB | Width dB |
|---|---:|---:|---:|---:|---:|---:|
| all | 156 | 95 | 0.0 | 2.0 | -0.3 | -0.3 |
| organ | 23 | 16 | 0.1 | 1.6 | -0.3 | -0.2 |
| sample | 22 | 17 | 0.0 | 0.9 | -0.6 | -0.4 |
| piano | 62 | 29 | -0.9 | 3.5 | -0.3 | -0.2 |
| synth | 49 | 33 | -0.1 | 1.7 | -0.1 | -0.9 |

Median gaps. Most programs match; the large ones are listed below. With the `tanh` drive of before D1208: 94 within limits.

## 3. Which unit

Each outlier of the `tanh` drive chain rendered with one effect kind at a time (`--split`).

| Program | Unit | Gap dB | Note |
|---|---|---|---|
| Scream Lead AT | amp | level +15.3 | amp off, drive |
| Burning Lead | amp | level +12.9, colour 11.7 | amp off, drive |
| Windhoek B3 II | amp | colour 21.9, level +3.9 | organ, amp off, drive |
| Jazz Guitar II | amp | colour 25.0, level +6.1 | Twin, drive 0 |
| Texas Nights J3 | amp | colour 17.8 | JC II |
| B3 70s Rock | amp | colour 8.1 | Twin II |
| Time Warp Saw | mod 2 | level -5.7 | oracle schedule, section 6 |

## 4. Switches, against the `tanh` drive chain

Measured before D1152 made `delay_fb_filter` a default.

| Switch | Programs changed | Better | Worse |
|---|---:|---:|---:|
| `clean_drive` (before D1198) | 18 | 6 | 3 |
| `delay_line` | 36 | 2 | 1 |
| `delay_fb_filter` | 34 | 3 | 1 |
| `compressor_first` | 26 | 3 | 7 |
| `delay_ping_pong` | 20 | 2 | 5 |
| `eq_comp_rate` | 130 | 5 | 2 |
| `compressor_response`, `chorus_ext40` | 3, 1 | 0 | 0 |
| `mod1_unit_calls`, `pump_clock_law`, `delay_swing`, `to_rotary_no_drive`, `mod1_rate_morph` | 0 | 0 | 0 |

Better or worse: the summed excess over the limits moves by more than 0.1.

## 5. The clean drive's input scale

| Program | `tanh` drive | `clean_drive`, scale 1 | `clean_drive`, scale 0.5 |
|---|---:|---:|---:|
| Scream Lead AT | +14.4 | -4.5 | -0.5 |
| Burning Lead | +13.1 | -6.1 | -0.2 |
| Windhoek B3 II | +5.1 | -6.8 | -1.7 |
| Dramatic Opening | +3.0 | -3.0 | +0.3 |
| Time Warp Saw | -11.3 | -15.4 | -15.4 (mod 2 and others) |

Level gap, dB, measured before D1152. D1198 takes 0.5.

## 6. Time Warp Saw: the oracle runs the FX units at half rate

The full chain is -15.4 dB against the oracle (7.2 dB colour). By unit: amp -5.5 dB, mod 2 (Spin) -5.7, delay +2.6, reverb -2.2. The amp gap is all EQ (bass -15, treble +15 dB): drive 0 leaves -5.6, a flat EQ 0.0.

**Call rate.** The firmware calls each unit 21,701 times a second, once per 2 frames of 43,402 Hz; a piano unit handles 2 frames a call, a synth unit 4 at twice the rate ([fx-unit-rates](fx-unit-rates.md), [fx-mod-call-rate](fx-mod-call-rate.md)). `lle_engine_run` calls once per 4 frames:

```bash
uv run python tools/lle_fx_call_rate.py --work W --lle-dir .reference/lle166 --oracle-exe target/release/lle_engine_run
# 18 calls: one per 4.00 frames, 2 frames a call, 50% of the signal
```

So a piano unit sees 2 of every 4 frames and a synth unit gets its 4 frames at `F`, not `2F`.

**EQ.** The synth unit words are the piano response designed for `2F` ([fx-eq-words](fx-eq-words.md) s8). At `F` every corner is an octave low. EQ alone, bass +15 dB, gain by octave band:

| Unit | | 62 Hz | 125 Hz | 250 Hz | 500 Hz |
|---|---|---:|---:|---:|---:|
| synth (FX core) | oracle | 11.4 | 6.9 | 3.1 | 1.1 |
| synth (FX core) | native | 14.0 | 11.4 | 7.4 | 3.6 |
| organ (PNO core 1, tone chip schedule) | oracle | 13.1 | 11.1 | 6.7 | 3.1 |
| organ | native | 13.4 | 11.5 | 7.4 | 3.6 |

**Spin.** One-off probes, not committed. The native Spin stage run on 2 of every 4 frames and upsampled by 2 reproduces the oracle on the piano unit of `Spin Wurly II`: residual -23 dB, level 6.1 / 5.2 dB (L / R) against 6.2 / 5.3. On the synth unit of Time Warp Saw no schedule tried went below a -5.9 dB residual, so that part is **not shown** to be all schedule.

**Conclusion.** No native change. The amp EQ gap is the oracle's. The Spin gap cannot be judged against this oracle. Separately, the default native Spin turns at half the firmware speed; `FirmwareFx::mod_call_rate` fixes that (D1215; on by default since D1314). Delay and reverb were not examined.

**Reach.** Sections 2 to 5 and the census compare FX core units against the same schedule. Static gain stages are little affected (ASSUMED); corners, LFOs and delay based effects are not reliable there. The organ amp on PNO core 1 is not affected.

## Implications

- The FX chain is mostly faithful; the census' effect shares were largely the sources' doing.
- The drive with the amp off was the largest fault. The clean drive closes most of it and is on by default (D1208).
- The `Twin` and `JC` voicings are still approximations (bean `ns4-4p0s`): they need the firmware cabinet, not a switch.

## Follow-ups

- Measure the scale at the Amp input with a tap, instead of the fit.
- The oracle FX pass once per 2 frames is an opt-in (D1520); the repeated census is in [fx-fw-rate-census](fx-fw-rate-census.md).
- Programs with several sources are not covered.

## 7. Rerun of 2026-12-26: firmware FX rate, current defaults

`main` @ `924d694c`, oracle renders of [census-families-2026-12-26](census-families-2026-12-26.md) (`NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1`), so the half-rate limit of section 6 does not apply. Level into the rack is now taken from the census medians (`--census-csv`: routing 10.1 dB, piano 0.8 dB); the fixed 8.5 dB piano value fed the piano rows 7.7 dB too hot after D1486. The default CSV is identical with and without `NS4_WAVE_TABLES` set, so the `synth_cab` columns below differ by the switch only. Data: [fx-same-input-2026-12-26.csv](data/fx-same-input-2026-12-26.csv), [with `--fx-on synth_cab`](data/fx-same-input-2026-12-26-synth-cab.csv). **EMPIRICAL**.

| Engine | Programs | Within limits | Level dB | Colour dB | Tail dB | Width dB |
|---|---:|---:|---:|---:|---:|---:|
| all | 157 | 107 | 0.0 | 1.1 | 0.2 | 0.0 |
| piano | 62 | 31 | -0.2 | 3.3 | 0.0 | 0.0 |
| synth | 49 | 38 | 0.0 | 1.0 | 0.6 | 0.0 |
| sample | 23 | 20 | 0.0 | 0.6 | 0.5 | -0.8 |
| organ | 23 | 18 | 0.0 | 0.3 | 0.7 | -0.1 |

With `synth_cab`: 109 of 157 (sample 22 of 23).

Section 2 (2026-12-22) had 95 of 156 and a median colour gap of 2.0 dB. The worst rows are now the piano Wah programs (`Classic Wah Clav` colour 16.5 dB, `Amped Phase Clav` 15.3 dB).

### 7.1 The candidates of the census with several sources

`Vintage Strings` (three sample layers) and `TapePiano AT` (piano and synth) were split with `lle_layer_solo` (`--ticks 14000`, note 60), run on the oracle with `lle_layer_parity.py run`, then `fx_same_input`.

| Part | Gap level dB, default | with `synth_cab` | Gap colour dB, default | with `synth_cab` |
|---|---:|---:|---:|---:|
| Vintage Strings A | -11.5 | -5.6 | 3.5 | 3.4 |
| Vintage Strings B | -10.7 | -4.8 | 6.6 | 6.1 |
| Vintage Strings C | -9.6 | -3.7 | 4.7 | 3.9 |
| TapePiano AT, synth layer | 4.0 | 4.0 | 6.4 | 6.4 |

One effect kind at a time on the three Vintage Strings layers (15 variants, `--split`):

| Unit | Gap level dB, default | with `synth_cab` |
|---|---:|---:|
| Amp (`Small`, drive 0) | -6.0, -6.0, -5.9 | -0.1, -0.1, -0.1 |
| Compressor | 0.0 on all three | 0.0 |
| Mod 2, delay, reverb | -2.3 to 0.2 | unchanged |

- **Amp: attributed.** The synth units run their own cabinet, about 6 dB louder ([fx-synth-cabinet](fx-synth-cabinet.md)). The port exists and is opt-in (`--fx-synth-cab`). With it all 15 variants are within limits. The full chain keeps -3.7 to -5.6 dB.
- **Delay feedback Ensemble, for the owner.** It became default in #1592 (`delay_fb_ens`). With `--fx-on no_delay_fb_ens` the full chain reads -10.2, -9.1 and -7.0 dB instead of -11.5, -10.7 and -9.6, so the default is now 1.3 to 2.6 dB further below this oracle. Colour is equal or better with it on (3.5, 6.6, 4.7 against 5.6, 7.1, 4.9). No default changed here.
- **TapePiano AT: open.** Amp mode 0, drive 3.5, treble -15 dB. The oracle's effect is a nearly flat 10.3 dB cut; the native one is 6.3 dB and changes the colour by 6.8 dB. Without the clean drive the level gap grows to 7.5 dB. `Burning Lead` also has mode 0 with a steep EQ and matches (colour 13.3 against 12.6 dB), so this is not shown to be a general EQ fault.
- **TapePiano AT, piano part: excluded.** The oracle's effects-on render on the piano bus tap is silent.

### 7.2 Absolute level of the LLE host buffer

**None exists.** No recording of the hardware at a known fader and output exists (bean `ns4-i0c8`, OQ86), so the host buffer has no dBFS reference. Levels are compared relative to the median gap of each oracle setup, and a constant bus or master error stays invisible.
