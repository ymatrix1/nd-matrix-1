# Synth validation: main against v0.1.20

- **Checked:** 2026-12-29
- **Sources (local, never committed):** Nord Stage 4 demo Part A (`_zksT69H30c`), the Audible Genius lesson clips in `.reference/audible-genius-nord-4/`, the factory backup. Scorer: `tools/synth_validate.py` and `tools/emu_vs_hw.py` of `main` at `48c07c6bc`, applied to both builds. Current: release `ns4` and `ag_synth` of `48c07c6bc`. Baseline: release binaries of tag `v0.1.20` (`7398e4a64`). Sets: `docs/research/data/synth_validation.json` (17 clips), `docs/research/data/emu_vs_hw_segments.json` (26 segments). A runner outside the repository called those modules' functions and saved one result per item, so an interrupted run could resume. Hardware excerpts and note events were prepared once and shared by both builds.
- **Question:** Did synth scores move between `v0.1.20` and `main`, and which opt-out explains each regression?

All numbers are EMPIRICAL: one run, lossy YouTube audio, one replay velocity. A lower score is closer to the hardware. Scores are stored to two decimals. Nothing from the clips is committed.

`main` moved to `278531261` (2026-12-29) after the run started. Those later commits are **not measured** here.

## 1. Short answer

| Set | v0.1.20 mean | main mean | Default variant | All variants |
|---|---|---|---|---|
| 17 clips (`strip+st+tbl`) | 3.4312 | 3.4294 | 1 worse, 2 better, 14 same | 204 pairs: 16 worse, 26 better, 162 same score |
| 26 segments (`default`) | 2.7162 | 2.7150 | 1 worse, 2 better, 23 same | 286 pairs: 19 worse, 19 better, 248 same score |

The largest score change in either direction is 0.06.

## 2. The 17 clips, `strip+st+tbl`

Each cell is v0.1.20 / main. Presence, brilliance and RMS are the gap to the hardware in dB, centroid in Hz.

| Clip | Role | Score | Presence | Brilliance | RMS | Centroid |
|---|---|---|---|---|---|---|
| lead_smooth | fit | 0.94 / 0.94 | -1.8 / -1.8 | -0.4 / -0.4 | -3.4 / -3.4 | +3 / +3 |
| lead_crunch | holdout | 0.68 / 0.65 | +1.3 / +1.2 | +1.1 / +1.0 | +3.4 / +3.4 | +37 / +35 |
| pad_silk | fit | 1.86 / 1.86 | -0.8 / -0.8 | -1.3 / -1.3 | -1.4 / -1.4 | -62 / -62 |
| mega_line | holdout | 4.74 / 4.74 | -6.9 / -6.9 | -5.0 / -5.0 | +3.1 / +3.1 | -161 / -161 |
| sci_fi_80s | fit | 1.25 / 1.25 | -1.5 / -1.5 | +1.8 / +1.8 | +7.8 / +7.8 | +201 / +201 |
| leaky_stabs | holdout | 1.19 / 1.21 | -0.3 / -0.3 | +1.2 / +1.2 | -4.0 / -4.0 | -70 / -70 |
| filter_bank | fit | 2.84 / 2.84 | -0.5 / -0.5 | -0.2 / -0.2 | -6.0 / -6.0 | +39 / +39 |
| phat_3osc | holdout | 1.79 / 1.77 | +2.2 / +2.1 | +2.3 / +2.3 | -3.4 / -3.4 | +235 / +234 |
| horizon_whl | holdout | 2.39 / 2.39 | -1.5 / -1.5 | +1.1 / +1.1 | -0.3 / -0.3 | -57 / -57 |
| sweep_12db | holdout | 2.24 / 2.24 | -3.2 / -3.2 | -4.7 / -4.7 | +4.7 / +4.7 | -271 / -271 |
| sine_pluck | holdout | 4.02 / 4.02 | -1.1 / -1.1 | +10.9 / +10.9 | +2.5 / +2.5 | -87 / -87 |
| ag_blip_saw | fit | 5.31 / 5.31 | +0.0 / +0.0 | -0.5 / -0.5 | -11.3 / -11.3 | -75 / -75 |
| ag_blip_square | fit | 3.29 / 3.29 | +0.1 / +0.1 | +0.2 / +0.2 | -11.2 / -11.2 | +49 / +49 |
| ag_zap_saw | holdout | 9.23 / 9.23 | -2.6 / -2.6 | -11.3 / -11.3 | +6.9 / +6.9 | -712 / -712 |
| ag_supersaw_0 | holdout | 6.07 / 6.07 | +2.8 / +2.8 | +1.8 / +1.8 | -8.1 / -8.1 | +367 / +367 |
| ag_supersaw_3 | holdout | 5.56 / 5.56 | -0.8 / -0.8 | -0.9 / -0.9 | -4.0 / -4.0 | -119 / -119 |
| ag_supersaw_10 | holdout | 4.93 / 4.93 | +0.0 / +0.0 | -0.0 / -0.0 | -5.3 / -5.3 | -43 / -43 |

## 3. Mean score of each variant, 17 clips

| Variant | v0.1.20 | main |
|---|---|---|
| legacy | 6.0294 | 6.0324 |
| strip | 4.8824 | 4.8800 |
| strip+p | 5.1582 | 5.1571 |
| strip+st | 4.8100 | 4.8082 |
| strip+tbl | 3.9812 | 3.9759 |
| strip+st+tbl | 3.4312 | 3.4294 |
| strip+st+tbl+kl | 3.4312 | 3.4294 |
| legacy-lfo | 3.4071 | 3.4047 |
| fw-env | 3.7594 | 3.7571 |
| fw-cutoff | 4.3276 | 4.3253 |
| settled | 3.4353 | 3.4335 |
| fw-cutoff+settled | 4.4812 | 4.4788 |

## 4. The 26 segments, `default`

| Segment | v0.1.20 | main |
|---|---|---|
| organ_b3 | 3.35 | 3.35 |
| organ_vox | 3.73 | 3.73 |
| organ_pipe | 1.08 | 1.08 |
| piano_dry | 2.21 | 2.21 |
| piano_felt_tr | 2.44 | 2.44 |
| piano_white | 2.43 | 2.43 |
| piano_pearl | 3.08 | 3.08 |
| piano_felt | 2.01 | 2.01 |
| synth_lead | 0.94 | 0.94 |
| synth_crunch | 0.68 | 0.65 |
| synth_silkpad | 1.86 | 1.86 |
| synth_filterbank | 2.84 | 2.84 |
| synth_sineplk | 4.02 | 4.02 |
| synth_megaline | 4.74 | 4.74 |
| synth_horizon | 2.39 | 2.39 |
| super_lp24_horizon | 2.39 | 2.39 |
| super_lp24_sidechain | 3.73 | 3.73 |
| super_lp24_oopad | 8.16 | 8.16 |
| super_lp24_believer | 2.69 | 2.69 |
| synth_12db | 2.24 | 2.24 |
| synth_phat3 | 1.79 | 1.77 |
| synth_80s | 1.25 | 1.25 |
| synth_leaky | 1.19 | 1.21 |
| pianopad_grand | 1.72 | 1.72 |
| fx_amp | 3.95 | 3.95 |
| fx_reverb | 3.71 | 3.71 |

## 5. Every clip and variant that got worse

| Item | Variant | v0.1.20 | main |
|---|---|---|---|
| lead_crunch | legacy | 8.11 | 8.14 |
| lead_crunch | strip+p | 4.43 | 4.44 |
| leaky_stabs | strip | 1.04 | 1.05 |
| leaky_stabs | strip+st | 1.23 | 1.24 |
| leaky_stabs | strip+tbl | 1.01 | 1.02 |
| leaky_stabs | strip+st+tbl | 1.19 | 1.21 |
| leaky_stabs | strip+st+tbl+kl | 1.19 | 1.21 |
| leaky_stabs | legacy-lfo | 1.18 | 1.19 |
| leaky_stabs | fw-env | 1.19 | 1.21 |
| leaky_stabs | fw-cutoff | 1.18 | 1.20 |
| leaky_stabs | settled | 1.19 | 1.21 |
| leaky_stabs | fw-cutoff+settled | 1.18 | 1.20 |
| sweep_12db | strip | 7.29 | 7.30 |
| sweep_12db | strip+p | 5.85 | 5.86 |
| sweep_12db | strip+tbl | 4.97 | 4.98 |
| sine_pluck | legacy | 12.32 | 12.35 |

## 6. Every segment and variant that got worse

| Item | Variant | v0.1.20 | main |
|---|---|---|---|
| synth_crunch | legacy | 8.11 | 8.14 |
| synth_sineplk | legacy | 12.32 | 12.35 |
| super_lp24_oopad | synth-coupled | 7.95 | 7.96 |
| super_lp24_oopad | synth-oracle | 7.95 | 7.96 |
| super_lp24_oopad | synth-filter-gain | 7.08 | 7.10 |
| super_lp24_oopad | synth-filter-gain+uw | 7.08 | 7.10 |
| super_lp24_oopad | super-1.5 | 8.26 | 8.27 |
| synth_leaky | default | 1.19 | 1.21 |
| synth_leaky | unison-weights | 1.19 | 1.21 |
| synth_leaky | synth-coupled | 1.19 | 1.21 |
| synth_leaky | synth-oracle | 1.19 | 1.21 |
| synth_leaky | synth-filter-gain | 1.20 | 1.21 |
| synth_leaky | synth-filter-gain+uw | 1.20 | 1.21 |
| synth_leaky | filter-law-2f | 1.19 | 1.20 |
| synth_leaky | fw-resonance | 1.19 | 1.21 |
| synth_leaky | synth-fw-filter | 1.10 | 1.12 |
| synth_leaky | no-knob-laws | 1.14 | 1.15 |
| synth_leaky | firmware-fx | 1.19 | 1.21 |
| synth_leaky | layer_a_only | 1.01 | 1.02 |

## 7. Attribution by opt-out

Scores of `main` with one opt-out added. `--legacy-all` selects the classic synth chain, which is not `v0.1.20`, so it cannot identify a change between the two builds.

| Clip | Variant | v0.1.20 | main | unison weights | delay fb flam | pedal gain | legacy all |
|---|---|---|---|---|---|---|---|
| leaky_stabs | strip+st+tbl | 1.19 | 1.21 | 1.29 | 1.21 | 1.21 | 0.74 |
| leaky_stabs | strip | 1.04 | 1.05 | 1.01 | 1.05 | 1.05 | 1.01 |
| sweep_12db | strip | 7.29 | 7.30 | 7.57 | 7.30 | 7.30 | 11.09 |
| lead_crunch | legacy | 8.11 | 8.14 | 8.12 | 8.14 | 8.14 | 8.02 |
| sine_pluck | legacy | 12.32 | 12.35 | 17.53 | 12.35 | 12.35 | 6.00 |

- `--legacy-delay-fb-flam` and `--legacy-pedal-gain` leave the score of `main` unchanged in all five rows.
- `--legacy-synth-unison-weights` changes the score, but returns the `v0.1.20` value in none of the five rows.
- **None of the regressions is attributed to any of these opt-outs.** The cause is not identified.
- Not run: opt-outs on the other worse rows of sections 5 and 6.

## Implications

- On these two sets and this scorer, the default variant is within 0.03 of `v0.1.20` in score (0.06 across all variants).
- The result says nothing about changes that these clips do not exercise.

## Follow-ups

- Bisect `v0.1.20..48c07c6bc` on `synth_leaky` if a 0.02 score change is worth explaining.
