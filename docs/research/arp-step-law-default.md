# Arpeggiator step law on against off, over the factory bank

- **Checked:** 2026-12-26, OS v1.66.
- **Sources (local, never committed):** factory bank; chip images built as in [native-vs-lle-full-sound](native-vs-lle-full-sound.md) section 6; `lle_census_native` with and without `--legacy-synth-arp-step-law`; `lle_engine_run` (dry variant).
- **Question:** does the step law ([D1297](../decisions/D1297-arp-step-law-opt-in.md), [arp-step-law](arp-step-law.md)) move the default arpeggios towards the LLE, now that patterns start on the first grid point ([sequencer-first-position](sequencer-first-position.md))?

Every number is **EMPIRICAL**: one note (48, velocity 100) held 2.85 s, one deterministic run each. The LLE is not the instrument.

## Method

The 29 factory programs with an Arp or Poly layer running. Correlation of the 5 ms RMS envelope with the LLE (1 = same rhythm). Mixed programs compare without the native piano.

## Result

| Item | Law off | Law on |
|---|---:|---:|
| Median correlation | 0.14 | 0.42 |
| Mean correlation | 0.14 | 0.42 |
| Programs better by more than 0.05 | | 20 |
| Programs worse by more than 0.05 | | 3 |

| Largest gains | Off | On | Losses | Off | On |
|---|---:|---:|---|---:|---:|
| A `Boxxx` | -0.04 | 0.94 | E `Helium Whl` | 0.42 | 0.27 |
| F `Moving Chords` | -0.03 | 0.84 | F `Unclocked Pad` | 0.32 | 0.22 |
| D `16th Note Bass` | -0.15 | 0.71 | F `ZigZag Arp J3` | 0.21 | 0.16 |
| F `Gravity Whl` | -0.03 | 0.74 | | | |
| F `FM Harpies` | 0.14 | 0.69 | | | |

No render holds a NaN or infinity; the highest peak is 0.35.

## Implications

Default on ([D1668](../decisions/D1668-arp-step-law-default.md)). Many programs stay far from 1: one envelope correlation does not say why.

## Follow-ups

- The three losses and the programs still below 0.3 (the value depends on the note: E `24 Frames J3` reads 0.72 at note 43 and 0.17 at note 48).
- The late first key window of pull request 1568.
