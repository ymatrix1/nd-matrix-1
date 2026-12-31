# The shaped release default: tried under D2026, not made

- **Checked:** 2026-12-30 (`main` `3f0b5336`)
- **Sources (local, never committed):** OS v1.66, factory bank v1.66, `lle_engine_run` through the firmware routing with `--live-return`, `tools/lle_piano_release.py --mixed`, `optin_sweep`.
- **Question:** can `--firmware-piano-shaped-release` become the default under [D2026](../decisions/D2026-standing-approval-for-firmware-proven-sound-changes.md)?

## 1. Conditions

| D2026 condition | State |
|---|---|
| 1. Algorithm and mapping VERIFIED | Met: words and tables (ARM), recursion and update rate (SMP oracle), code of the sounding key (ARM runs with `--octave`: EP1 note 48 takes code 25, 23 at +1, 28 at -1) |
| 2. Proven on the LLE by a committed check | `tools/lle_piano_release.py` |
| 3. Opt-out | Built and checked on a trial branch: equal to `main` in 55 of 55 programs (RMS and peak) |
| 4. `render_hash`, sweep, guard | `render_hash` unchanged (`4fc15593...` with the OS file). 384 programs: 55 change, RMS -0.08 to 0.00 dB, no NaN, new silence or new clip. 17 clip guard not run |
| 5. No program worse without explanation and fix | **Not met**, section 2 |

## 2. Against the LLE, the 55 programs that change

Dry renders, note 60, velocity 100. Mean absolute gap of the 10 ms release curves, floored at -60 dB, engine release to shaped. Closer and further: more than 1 dB. EMPIRICAL.

| Span | Median | Mean | Closer | Further |
|---|---|---|---:|---:|
| 0 to 180 ms | 18.2 to 3.3 | 16.6 to 4.4 | 46 | 1 |
| 100 to 300 ms | 31.3 to 1.8 | 25.9 to 4.1 | 46 | 2 |
| 300 to 600 ms | 9.3 to 0.0 | 9.3 to 1.9 | 42 | 0 |

Worse by more than 0.25 dB at 0 to 180 ms:

| Program | Gap | Piano |
|---|---|---|
| `Shiny Synth Keys` | 11.2 to 15.4 | EP1 Deep Timbre |
| `Dark Matter Mk I` | 10.7 to 11.6 | EP9 Stockholm |
| `NS4 Palette` | 5.8 to 6.6 | two pianos, the LLE binds one |
| `Simple Tune` | 1.9 to 2.4 | EP5 BrightTines, layer B |

With the organ and synth layers cut (`lle_census_native --ablate pianosolo`) the first, second and fourth keep the same numbers, so the piano is the source.

## 3. What is known about the cause

- The shaped fall silences an EP note in about 30 ms. What sounds after that is the key-up sample: with the engine's key-up voice removed (temporary patch) `Soft Mk I` and `Classic Wurly` are silent from 50 ms.
- On `Shiny Synth Keys` the LLE is at -8, -17 and -48 dB at 50, 100 and 150 ms after the note off, the engine at -14, -49 and -62. The engine's 80 ms tail covered that difference.
- The key-up level word is not the cause: the LLE writes `F15` 0.181 and the engine 0.203 (`DM 0x9252A`, probe).
- Why the LLE's key-up lasts longer (stroke start, decay word or step) is not traced.

So the difference is explained down to the key-up sample and not fixed. The switch stays opt-in.

## Follow-ups

1. Trace the key-up voice of EP1 in the LLE (stroke, start position, rate word) against the engine's.
2. `--firmware-piano-release-time` stays opt-in: the three uprights further from the LLE are not explained ([piano-release-lle-2026-12](piano-release-lle-2026-12.md)).
3. The Clavinet keeps its default (D1862).
