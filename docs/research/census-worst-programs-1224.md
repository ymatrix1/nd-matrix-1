# The worst non-synth programs of the 2026-12-24 census, and the silent ones

- **Checked:** 2026-12-24 (`main` @ `fdd6589e`, OS v1.66, release build)
- **Sources (local, never committed):** `Nord Stage 4 Factory Restore RevK v1.66.ns4b`, the v1.66 LLE images of [native-vs-lle-full-sound](native-vs-lle-full-sound.md) s6, `tools/lle_full_census.py`, `tools/lle_census_metrics.py`, per-effect and per-layer copies of the programs. Census rows: branches `research/census-1224-part1..8`.
- **Question:** why do seven programs top the census, and why is the oracle silent on six?

Every number is **EMPIRICAL**: one deterministic run, core against the LLE, no hardware recording. Scores are those of `lle_census_metrics.py` (1.0 is one limit).

## 1. Short answer

1. All 13 rows reproduce on `main` to the digit.
2. No program needs a new port. Each gap is covered by an existing opt-in, an open pull request, or a fault of the oracle.
3. All six silent rows are oracle limits. Two causes found later (s4, s3) correct the first version of this note.

## 2. Worst programs

"Half rate" is the census oracle. "Firmware rate" adds `NS4_LLE_FX_FW_RATE=1` (D1520).

| Program | `main`, half / firmware rate | With the fix, half / firmware rate | Cause | What closes it |
|---|---|---|---|---|
| TapePiano AT (C) | 9.40 / 8.60 | 4.30 / 4.38 | raw filter type 3 (LP+HP) plays as LP12 | `--synth-stage3` (D177, opt-in) |
| Wooden Queen (F) | 7.72 / 7.25 | 3.50 / 0.97 | pitch envelope stops at half level, the note sounds an octave up; then FX at half rate | open PR #1525, then the firmware-rate oracle |
| Clav LFO Wah Whl (B) | 6.76 / 6.76 | 2.48 / 2.48 | native 80 ms release against the firmware's shaped fall (tail +67.6 to 0.0 dB) | `--firmware-piano-shaped-release` (opt-in). The rest is Wah behind the piano tap (oracle limit) |
| OD Rock Bass (F) | 6.25 / 4.80 | none | effects off the two agree (colour 0.2 dB); comp and reverb add the same level to 0.1 dB; Amp is s4 | the FX FIR in the oracle (s4) |
| Tines Layer (A) | 5.78 / 5.55 | 0.63 / 0.57 | FM and filtered layers of the default engine | `--synth-fw-fm --synth-wave-tables` (opt-in) |
| Vintage Strings (F) | 5.70 / 4.80 | none | comp adds +4.7 dB on both sides; Amp is s4; one stand-in sample serves three layers | the FX FIR in the oracle (s4) |
| Jazz Guitar II (A) | 5.62 / 4.03 | 5.53 / 3.95 | effects off the two agree (colour 0.2 dB); the oracle's delay is stereo, native mono; Amp is s4 | `--fx-delay-fb-chorus` (opt-in) gives the width (oracle 2.6 dB, native 1.7, delay alone); the rest is the oracle's FIR (s4) |

No default changes: each switch above lacks a hardware recording (D22).

## 3. The six silent programs

Each was rendered with one effect kind at a time.

| Program | Silent with only | Setting | Reading |
|---|---|---|---|
| Rotor Clav, Rotor EP (D) | Amp | amp mode 7, To Rotary | the piano oracle configuration loads no rotary |
| DistantGrand (F), RoomUpright Whl (E) | Delay | mix 127, 20 ms | the dry path is muted by the mix law and no echo comes out (also over 2 s on DistantGrand) |
| J3 Super Sawz (E) | Delay | mix 127, 20 ms | the same on the firmware routing |
| Silent Upright (F) | Amp / EQ | Small II, bass, mid and treble -15 dB | without the FX FIR the layer lands at -91 dBFS, under the -90 floor. With it, the program sounds (s4) |

**Why there is no echo.** On the instrument the ARM's PRU0 co-processor reads the delay taps of piano and synth units from SDRAM and hands them to the DSP ([fx-delay-pru](fx-delay-pru.md)). The LLE does not emulate the PRU. **ASSUMED** to be the whole cause: in J3 Super Sawz the unit's mix words arrive (send 1.0, dry 0.000244) and no echo leaves, and all three programs delay a piano or synth layer. `NS4_LLE_PRU_DELAY=1` now emulates that path on the firmware routing: J3 Super Sawz echoes, and so do DistantGrand and RoomUpright Whl with the piano on the firmware routing ([lle-pru-delay](lle-pru-delay.md)).

## 4. The oracle's Amp on a synth layer (resolved 2026-12-25)

The first reading of this note (a fault of the block scheduling) was wrong. The synth cabinet `0x122B1D` computes its lags 64 to 129 on the FX chip's FIR0 accelerator, kicked every eighth pass ([fx-synth-cabinet](fx-synth-cabinet.md) s2, s7). That model is the opt-in `NS4_LLE_FX_FIR=1`, which only `lle_golden` read; `lle_engine_run`, and so the census, ran without it. Eight passes are 16 host frames, hence the lines at `n x F / 16`.

`lle_engine_run` now reads the variable too. With `NS4_LLE_FX_FW_RATE=1` and `NS4_LLE_FX_FIR=1`, Jazz Guitar II's amp-only render has no lines at those frequencies and sits within 1.2 dB of native in every third octave from 250 Hz to 4 kHz (1.8 dB at 200 Hz, 2.2 dB at 5 kHz).

| Program | Census oracle | Both switches | Both switches, native `--fx-synth-cab` |
|---|---:|---:|---:|
| Vintage Strings | 5.70 | 1.07 | 1.27 |
| OD Rock Bass | 6.25 | 2.67 | 2.00 |
| Jazz Guitar II | 5.62 | 3.90 | 2.08 (1.90 with `--fx-delay-fb-chorus` too) |
| Silent Upright | silent | 4.87 | 6.87 |

- Vintage Strings' Amp no longer separates the two: score 1.07 is under one limit but for 7 percent.
- Silent Upright now sounds. Native is 14.6 dB over it after the census offset, and 8.9 dB with effects off, so the gap is in the synth source and not attributed here.
- Every other row of s2 scores the same with and without the FIR.
- `--fx-synth-cab` helps the level of two programs and hurts two, so it stays opt-in.

### Every synth Amp or EQ block (2026-12-25)

The 176 census rows with an Amp or EQ block on a synth layer, each rendered wet with the FIR off and on (`NS4_LLE_FX_FW_RATE=1` both times, main merged into the branch of #1566). 7 carry an Amp Sim (modes 1 to 6, the `synth_amp_model` rows). Exactly those 7 renders change; the other 169 are byte-identical. EMPIRICAL.

| Program | FIR off: score, colour dB, level dB | FIR on |
|---|---:|---:|
| J3 Soul Lead | 7.28, 29.1, -5.2 | 4.97, 6.6, -14.9 |
| Vintage Strings | 4.80, 9.7, +14.4 | 1.07, 4.3, -2.1 |
| OD Rock Bass | 4.80, 19.2, -2.3 | 2.67, 2.9, -8.0 |
| Texas Nights J3 | 4.08, 16.3, +8.0 | 2.29, 2.5, -5.6 |
| Jazz Guitar II | 4.03, 16.1, -10.2 | 3.90, 4.8, -11.7 |
| Vibra-Spin Whl | 3.45, 13.8, -3.2 | 2.07, 6.4, -6.2 |
| Silent Upright | silent | 4.87, 6.1, +14.6 |

With the FIR on, the `uop` and `interp` SHARC tiers give identical WAVs (Jazz Guitar II, Amp only).

## 5. Census flags

`lle_census_native` now writes `oracle_limits` to its index and `lle_census_metrics.py` puts them in `flags`. Scores and groups are unchanged, and so are the native renders (byte-identical on the 13 rows).

| Flag | When |
|---|---|
| `piano_to_rotary` | a piano-only program sends a piano layer To Rotary |
| `delay_full_wet` | a compared layer's delay mix is at the top |
| `synth_amp_model` | a sounding synth layer runs an Amp Sim (modes 1 to 6); dropped when the oracle ran with `NS4_LLE_FX_FIR=1` |

## Implications

- Ranking by score mixes engine gaps with oracle faults. Read `flags` before picking a row.
- A census meant to judge effects should run with `NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1`.
- The FM, LP+HP and shaped-release switches each remove a large gap on these programs. A default flip is the owner's decision.

## Follow-ups

- Make the firmware routing the census default for piano programs, so that the PRU path reaches them there.
- Re-run the full census with both switches: every synth program with an Amp Sim moves.
- A hardware clip for each switch of s2.
