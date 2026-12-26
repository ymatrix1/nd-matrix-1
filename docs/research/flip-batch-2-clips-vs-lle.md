# Flip batch 2: the clips that got worse, checked against the LLE

- **Checked:** 2026-12-24, OS v1.66, `claude/flip-batch-2` at `c89ac9f1`.
- **Sources (local, never committed):** factory bank v1.66, OS v1.66 chip images built as in [native-vs-lle-full-sound](native-vs-lle-full-sound.md) s6, `tools/lle_full_census.py`, `tools/synth_env_law_census.py`. One note (60, velocity 100, held 0.33 s).
- **Outcome:** the owner removed the cutoff factor from batch 2 on 2026-12-24 (D1467). "Batch 2" below means `c89ac9f1`, factor on. Unison start phase and the sample pitch law also went back to opt-in on 2026-12-25.
- **Question:** the 17 clip guard (PR 1491) scores batch 2 worse than `main`, mostly through `--synth-filter-law 1.0`. Is a piece of the firmware filter path missing that the fitted factors stood in for?

All numbers are **EMPIRICAL**: one deterministic run against the LLE, which is not the instrument. The hardware clips were not available for this run.

## 1. Seven factory programs behind the worse clips

`excess` and the gaps are those of [synth-env-law-census](synth-env-law-census.md) (wet render, limits ASSUMED). `colour` is in dB; lower is closer to the LLE.

| Program | `--legacy-synth-filter-law`: excess / colour | batch 2 default | batch 2 + `--synth-fw-env-law` |
|---|---:|---:|---:|
| `Smooth Lead` | 0.00 / 3.4 | 0.54 / 6.2 | 0.00 / 1.4 |
| `Silk Pad` | 3.97 / 15.2 | 2.59 / 10.0 | 1.52 / 5.7 |
| `Horizon Whl` | 0.13 / 4.5 | 0.65 / 4.5 | 0.11 / 2.3 |
| `12dB Sweep` | 3.68 / 5.1 | 2.41 / 5.7 | 2.87 / 2.8 |
| `80s Sci-Fi` | 1.09 / 5.0 | 0.80 / 3.4 | 0.80 / 3.4 |
| `Mega Line Whl` | 0.78 / 7.1 | 0.05 / 4.2 | 0.05 / 4.2 |
| `Leaky Stabs II` | 0.00 / 3.1 | 0.00 / 3.1 | 0.00 / 3.1 |
| **total / median** | **9.65 / 5.0** | **7.04 / 4.5** | **5.41 / 3.1** |

- Against the LLE the fitted factors are not better in total than batch 2 (9.65 against 7.04).
- The missing piece on `Smooth Lead`, `Silk Pad`, `Horizon Whl` and `12dB Sweep` is the filter envelope law outside Ladder24 (`--synth-fw-env-law`, opt-in, [D1326](../decisions/D1326-synth-env-law-stays-opt-in-after-lle-census.md)). With factors off it brings the colour of all four closer.
- `12dB Sweep` gets louder against the LLE with the law (level gap 6.6 to 9.7 dB; factors on reads 12.3). The cause is not traced (OQ57 names the per type filter input gain as a suspect).
- `80s Sci-Fi`, `Mega Line Whl` and `Leaky Stabs II` do not move with the law. The LLE is as close or closer on batch 2 than with the factors, while the clips prefer the old values (`mega_line` 3.22 against 6.79, `leaky_stabs` 1.70 against 2.74). This difference between LLE and clips is **not explained**.

## 2. Unison sync (`Leaky Stabs II`)

Level free third octave difference against the dry LLE render, first 3 s from the onset: batch 2 default 3.00 dB, `--legacy-synth-unison-sync` 6.08 dB. The LLE supports the flip; the clip does not.

## 3. `Horizon Whl` between 1 and 8 kHz

Dry render, one FFT over the first 0.33 s from the onset, Hann. Each band is relative to the total of its own render; the table is native minus LLE in dB (EMPIRICAL, one run).

| Variant | 1 to 2 kHz | 2 to 4 kHz | 4 to 8 kHz |
|---|---:|---:|---:|
| fitted factors (default) | +4.3 | +7.3 | +4.5 |
| `--synth-filter-law 1.0` | -2.6 | -6.0 | -11.8 |
| `--synth-filter-law 1.0 --synth-fw-env-law` | +0.4 | +1.0 | -2.7 |

The loss under the chip factor is against the fitted factors, which are themselves brighter than the LLE here. With the envelope law added, 1 to 4 kHz is within 1.0 dB of the LLE.

## Implications

- `--synth-fw-env-law` was outside the scope of batch 2 and D1326 asks for a clip score before it flips.
- No constant was tuned.

## Follow-ups

- On the owner's machine: the 17 clip guard with `--synth-filter-law 1.0 --synth-fw-env-law` (`ag_synth` key `fw_env=1`).
- `ag_zap_saw` has no factory program and was not compared.
- Trace the level of `12dB Sweep`, and the clip against LLE difference on `Mega Line Whl`.
