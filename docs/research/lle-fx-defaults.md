# The LLE at the firmware's FX behaviour by default

- **Checked:** 2026-12-26, OS v1.66, `main` at `3332c278`, release binaries.
- **Sources (local, never committed):** the v1.66 ARM and DSP images and boot EEPROM ([native-vs-lle-full-sound](native-vs-lle-full-sound.md) s6), the factory bank, `tools/lle_full_census.py`, `tools/lle_census_metrics.py`, `fx_same_input --split`, `lle_layer_solo`.
- **Question:** can the opt-in FX paths of the LLE be the default, and why did some programs get worse at the firmware FX rate (D1520)?

Every number is **EMPIRICAL**: one deterministic run each, native against the LLE, no hardware.

## 1. FX pass rate

### 1.1 The programs that got worse

Gaps are native minus oracle. "Dry" is effects off, which the rate does not change. Only these three programs were traced: the other worse programs and the longer tail gaps of [fx-fw-rate-census](fx-fw-rate-census.md) s3 and s4 are **not explained**.

| Program | Dry level gap | Wet level gap, half rate | Wet level gap, firmware rate | Cause |
|---|---:|---:|---:|---|
| Flammable AT | 14.3 | 11.1 | 14.5 | The source gap. At half rate the effects hid 3 dB of it |
| Unclocked Pad | 26.5 | 19.1 | 28.4 | The source gap. At half rate the effects hid 7 dB of it |
| Crackle n Pd Whl | 13.7 | 15.8 | 24.8 | Native HP24 an octave low (1.3) |

### 1.2 One effect at a time (same input into both chains)

Flammable AT, what each effect changes against the dry signal, level in dB:

| Effect | Oracle, half rate | Oracle, firmware rate | Native |
|---|---:|---:|---:|
| Amp | -1.4 | -3.7 | -3.8 |
| Delay | -0.4 | -1.4 | -1.5 |

At the firmware rate the oracle and the native port agree within 0.2 dB.

### 1.3 HP24 on a synth unit

Crackle n Pd Whl, synth layer A alone, the `HP24` amp only:

| Side | Level change dB | Colour change dB |
|---|---:|---:|
| Oracle, half rate | +2.0 | 17.0 |
| Native | +2.0 | 17.0 |
| Oracle, firmware rate | -7.6 | 21.5 |
| Native with the cutoff index raised by 12 (one octave; local edit, not committed) | -8.4 | 21.5 |

A synth unit handles 4 frames a call at `2F` ([fx-unit-rates](fx-unit-rates.md)), which left `LP24` unchecked. The pair has no rate word, so its corners follow the unit rate. The native port runs it at `F` (D314), an octave low on synth units. The half rate oracle had the same fault, which is why the two agreed. The native port is not changed here. Changed since: [D1761](../decisions/D1761-synth-unit-lp24-hp24-at-twice-the-frame-rate.md) runs the synth units' pair at `2F`.

## 2. FIR0 (synth Amp Sim images)

The seven factory programs with a synth Amp Sim, both sides with effects on, firmware FX rate. Colour and level are native minus oracle, dB.

| Program | Colour, FIR off / on | Level, FIR off / on |
|---|---:|---:|
| Jazz Guitar II | 15.8 / 4.6 | +0.3 / -1.3 |
| J3 Soul Lead | 25.2 / 7.0 | +4.7 / -5.0 |
| OD Rock Bass | 19.9 / 2.9 | +8.6 / +3.0 |
| Texas Nights J3 | 16.1 / 2.3 | +18.9 / +5.3 |
| Vibra Spin Whl | 13.3 / 5.1 | +5.8 / +2.7 |
| Vintage Strings | 11.5 / 3.2 | +21.0 / +5.2 |
| Silent Upright | oracle silent / 6.2 | oracle silent / +25.3 |

The colour gap falls for every program. The level gap does not always: J3 Soul Lead goes from +4.7 to -5.0 dB, and Silent Upright, silent before, reads +25.3 dB. Neither is explained.

`--dsp-threads 4` gives the same WAV as one thread (J3 Soul Lead). The chain finishing before the next pass stays ASSUMED.

## 3. PRU0 delay path (full-wet delays)

No environment variable set, the census as it runs by default. Score against native (1 is inside every limit).

| Program | Before (path off) | Default now |
|---|---|---|
| J3 Super Sawz (synth) | oracle silent | 2.41 |
| RoomUpright Whl, DistantGrand (piano) | oracle silent | oracle silent (bus tap, assumed routing: no path) |
| RoomUpright Whl, DistantGrand with `--piano-post-stage` | oracle silent | 1.80, 1.23 |

The two piano programs need the firmware routing, which a piano reaches only with the SMP gate stand-in (`--piano-post-stage`, ASSUMED), so that stays opt-in. The order of the PRU blocks against a pass and FX core 2's buffer offset stay ASSUMED ([lle-pru-delay](lle-pru-delay.md) s2).

## 4. To Rotary and the routing default

| Program | Before | Default now |
|---|---|---|
| Rotor Clav (census) | oracle silent | score 1.50 |
| Rotor EP (census) | oracle silent | score 1.23 |
| Vintage Vox J3, Vox DC5 (`lle_engine_run`, no `--fx-routing`) | silent | audible |
| The same with `--fx-routing assumed` | silent | silent |

- To Rotary: the ring sizes, the rotary input routine and the ARM's send gains are from the images ([lle-piano-to-rotary](lle-piano-to-rotary.md)). The wire from the FX transmitter to PNO core 1 stays ASSUMED, as the pairing of every ring of the firmware routing does. It is on in the census because the alternative is a silent program; `NS4_LLE_TO_ROTARY=0` opts out.
- Vox and synth: the assumed routes deliver no organ and no synth voice bus to the FX cores, so the firmware routing is the `lle_engine_run` default.
- Not changed: `lle_golden` (`NS4_LLE_FW_ROUTING=1` stays opt-in, its replay matrix does not run the routing hook), and the piano on the firmware routing (`--smp-gates`, a stand-in).
- The firmware routing hook ties all nodes, so `--dsp-threads` runs one pass at a time there; with the firmware FX rate a run does twice the FX passes.

## 5. All 384 factory programs, before and after

The full sound census as it runs with no environment variable set: `main` at `3332c278` against all four defaults. 764 oracle runs a side, none failed. Data (names and numbers only): [lle-fx-defaults-census.csv](data/lle-fx-defaults-census.csv).

| | Before | After |
|---|---:|---:|
| Scored | 373 | 377 |
| Inside every limit (score 1 or under) | 84 | 93 |
| 1 to 3 | 210 | 212 |
| 3 to 6 | 68 | 62 |
| 6 or more | 11 | 10 |
| Median score | 1.70 | 1.65 |
| Colour over 4 dB | 217 | 213 |
| Width over 10 dB | 52 | 37 |
| Silent in the oracle only | 6 | 2 |

63 programs are better by more than 0.25 and 33 are worse. None turns silent. Newly scored: Rotor Clav 1.50, Rotor EP 1.23, J3 Super Sawz 2.41, Silent Upright 5.05. Still silent in the oracle: RoomUpright Whl, DistantGrand (s3).

The 33 worse, sorted by what the evidence covers:

| Group | Programs | What is known |
|---|---:|---|
| A synth unit runs `LP24` or `HP24` | 10 | The native pair is an octave low (s1.3). Tested on Crackle n Pd Whl only; for the other nine it is the expected cause, not shown. Largest: Crackle 1.90 to 4.88, Unclocked Pad 3.50 to 6.08, EP Steps 1.73 to 4.08 |
| The wet gap is now closer to the dry gap (level plus colour) | 13 | The effects agree better than before and the source gap shows, as on Flammable AT (s1.1). A summary measure, not a per effect test |
| Neither | 10 | **Not explained.** All end under 3.0: Night Gaunts Whl, Leaky Stabs II, Lush 12db Pad, Sweet EP Pad, Modern Descender, Marimba Pad Whl, Wormhole Organ, Innocense, Cassette Pad AT, Snappy Syn Brass |

Over the 373 programs scored on both sides, the median of `|wet level gap - dry level gap| + |wet colour gap - dry colour gap|` goes from 1.6 to 1.4 dB (mean 3.6 to 3.2).

## Implications

- The firmware rate is the default with `--fx-routing firmware`. `NS4_LLE_FX_FW_RATE=0` opts out.
- The 2:1 output step and the one tick timing between cores stay ASSUMED (D1520).

## Follow-ups

- `NS4_LLE_FX_FIR=0` opts out of the FIR.
- `NS4_LLE_PRU_DELAY=0` opts out of the PRU0 path.
- `--fx-routing assumed` and `NS4_LLE_TO_ROTARY=0` opt out of the routing and the rotary loop.
- Explain the 10 worse programs of s5 that neither group covers.
- Done: the native `LP24` / `HP24` of synth units run at `2F` (D1761, bean `ns4-lph2`).
