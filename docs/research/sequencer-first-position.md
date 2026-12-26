# Gate and pattern position at the first grid point

- **Checked:** 2026-12-26, OS v1.66.
- **Sources (local, never committed):** factory bank; chip images built as in [native-vs-lle-full-sound](native-vs-lle-full-sound.md) section 6; `lle_engine_run` (firmware routing, dry variant), `lle_census_native` before and after the change.
- **Question:** section 4.2 of [factory-bug-programs-vs-lle-w14](factory-bug-programs-vs-lle-w14.md): does position 0 at time 0 line the engine up with the LLE?

Every number is **EMPIRICAL**: one deterministic run each. The LLE is not the instrument.

## Method

- One note at velocity 100, key down at tick 1500, held 2.85 s; notes 43 and 48.
- Correlation of the 5 ms RMS envelope over 2.85 s against the LLE (1 = same rhythm), mean of the two notes. Mixed programs compare without the native piano, as the oracle carries none.
- The programs are all 15 of the factory bank that the two changes can reach: the one with a Gate pattern (A:17) and the 14 with an Arp or Poly pattern and KB Sync off.

## Result

Default options (the Gate change; the step law is off):

| Program | Before | After |
|---|---:|---:|
| A:17 `Dual Gates` | 0.41 | 0.67 |
| the 14 Arp / Poly pattern programs | unchanged | unchanged |

With `--synth-arp-step-law`:

| Program | Before | After |
|---|---:|---:|
| A:29 `Boxxx` | 0.77 | 0.95 |
| A:17 `Dual Gates` | 0.41 | 0.67 |
| F `Moving Chords` | 0.15 | 0.79 |
| E `24 Frames J3` | -0.04 | 0.72 |
| F `Synth Engine` | 0.34 | 0.67 |
| A `Momentum Whl` | 0.25 | 0.81 |
| F `Gravity Whl` | 0.42 | 0.70 |
| C `Gravity Pattern` | 0.27 | 0.49 |
| F `Rudiments` | 0.32 | 0.51 |
| D `16th Note Bass` | 0.61 | 0.64 |
| F `FM Harpies` | 0.61 | 0.64 |
| F `ScissorSplit Whl` | 0.19 | 0.21 |
| D `Mirror Image Pad` | 0.06 | 0.06 |
| F `Unclocked Pad` | 0.38 | 0.38 |
| D `Calling Whl` | 0.03 | 0.01 |

With the ten synth switches of W14 section 1 added, A:17 reads 0.90 and `Moving Chords` 0.82.

## Not determined

| Item | State |
|---|---|
| Power-on against program load | The harness loads the program at power-on, so it cannot tell them apart. The engine counts from its own start; loading a program into a running engine does not restart the grid |
| KB Sync on | The reset is itself a grid point and takes position 0, as before (ARM, [arp-step-law](arp-step-law.md) section 6). Without the step law an Arp pattern still starts at its second step (unchanged) |
| Master Clock stop and start | Not run |
| A:29 kick pitch (36 Hz native, 42 Hz LLE) and layer B level | Not explained, left open |
| Programs still low | Cause not looked at |

## Implications

The position offset of `Boxxx`, `Moving Chords`, `Synth Engine` and `Dual Gates` was one cause. The step law itself stays opt-in; these numbers are further evidence for its flip.

## Follow-ups

- Sweep and decide `--synth-arp-step-law` (bean `ns4-k7qd`).
- A:29 kick pitch and layer B level (bean `ns4-p3gt`).
