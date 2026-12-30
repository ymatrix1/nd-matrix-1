# Synth oscillator stand-ins: what plays by default

- **Checked date:** 2026-12-28, `main` at `7398e4a6`, OS v1.66, release build, `NS4_WAVE_TABLES` set.
- **Sources (local, never committed):** the factory bank, the LLE (`tools/lle_full_census.py`, `lle_census_variants.py`, `lle_census_metrics.py`). Data: [synth-shape-saw-default.csv](data/synth-shape-saw-default.csv), [synth-fm-census-2026-12-28.csv](data/synth-fm-census-2026-12-28.csv).
- **Question:** for `SHAPE` saw, `WAVE` and FM (bean `ns4-fg17`), what should the default be, and are the FM depth `x` and level checked against the firmware?

One note (60), effects off unless stated. The oracle is not the instrument. Tags: `EMPIRICAL` (one run).

## 1. SHAPE saw

20 factory programs sound it. `--synth-fw-shape` (stage verified, D1291) against the default, gaps to the LLE with effects on (native minus oracle, dB); 5 programs move:

| Program | Level off / on | Colour off / on |
|---|---:|---:|
| `Forever Split` | 2.0 / -1.0 | 5.4 / 1.6 |
| `Hybrid Strings 2` | 0.7 / -1.0 | 2.8 / 2.3 |
| `Big Analog Pluck` | 6.8 / 6.5 | 2.8 / 2.9 |
| `Calling Whl` | -1.5 / -1.6 | 1.9 / 2.3 |
| `Leaky Stabs II` | 0.1 / -6.1 | 3.0 / 8.1 |

`Leaky Stabs II` is a program of the D22 guard set and moves well away from the LLE. The switch stays off. Traced 2026-12-29 to the native osc envelope attack ([synth-osc-env-attack](synth-osc-env-attack.md)).

## 2. WAVE

The firmware bank is already the default whenever `NS4_WAVE_TABLES` names the user's OS image (D127, D1259a). Without the file the tables do not exist in the repository (D128), so the placeholder is the only possible default.

## 3. FM depth and level

- `x` is the Osc Ctrl spread word `DM(0xC1F91)`: ported and `VERIFIED` against LLE readings (D1313a, `the_law_reproduces_the_lle_readings`). The census text "x assumed" is out of date. The LFO term was not re-measured on FM.
- Level: the stage convention matches the LLE voice record of `Synth Clarinet` within 0.01 dB (D1259).
- On the 12 synth-only FM programs, the level gap minus the median of the 25 FM programs (8.7 dB, the harness offset is not separated) is within 3 dB for 9. `Aeon Pad Whl` (+7.7), `FM Harpies` (+5.4) and `Hip split` (+4.5) are louder than the oracle. 5 of the 12 are over the 4 dB colour limit.

## Implications

- No default changes.
- The FM outliers are program level differences with several possible causes (filter, unison, layer mix); they are not evidence against the stage level.

## Follow-ups

- D22 clip guard with `--synth-fw-shape --synth-osc-env-linear-attack` (bean `ns4-sawl`).
- Split the three loud FM programs by layer against the LLE.
