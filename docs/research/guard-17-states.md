# 17 clip guard on main, legacy, flip batch 2 and two open branches

- **Checked:** 2026-12-24, OS v1.66, release builds (`cargo +1.100.0 --offline`), Windows, owner's machine, `NS4_WAVE_TABLES` set to the v1.66 update file.
- **Sources (local, never committed):** the Part A video, the factory backup and the three lesson WAVs under `.reference/`; `tools/synth_validate.py`, variant `strip+st+tbl`. Numbers: [guard_17_states.json](data/guard_17_states.json).
- **Question:** what do the 17 clips score in each state, and which switch is behind each clip that got worse?

Score is the mean absolute band delta against the hardware clip in dB; lower is better. No constant was tuned and no default was changed. All tags below are EMPIRICAL (clip scores) unless a row says otherwise.

## 1. States

| Key | Code | Render |
|---|---|---|
| a | `main` `bb314461` | `legacy` variant plus `--legacy-all` |
| b | `main` `bb314461` | default |
| c | `claude/flip-batch-2` `bff3b829` (#1467), as is | default |
| p1452 | `main` plus `4ae199a9` (#1452), merged locally | default |
| p1448 | `main` plus `ac06456a` (#1448), merged locally | default |
| b+drive, p1448+drive | `main`, and `main` plus #1448 | `--synth-filter-drive` |
| b+legacy unison weights | `main` | `--legacy-synth-unison-weights` |

`ag_synth` takes no `--legacy-*` flag and no `--synth-filter-drive`:

- State a on the six lesson clips is `chain=legacy fw_lfo=0`, not a full `--legacy-all`.
- States b and c, and every later column, pass `ladder_rate=1 osc_pre_filter=1 env_ladder=1 settled=1` so the lesson clips render the engine default. Without these keys (as the runs that gave 3.4947 and 3.5712 appear to have done) `ag_zap_saw` reads 6.80 on `main` and 10.42 on flip batch 2, and the means are 3.635 and 4.733.
- The drive columns do not change the lesson clips.

## 2. Score

| Clip | a | b | c | p1452 | p1448 | b+drive | p1448+drive | b+legacy unison weights |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `lead_smooth` | 4.84 | 0.93 | 4.27 | 0.93 | 0.93 | 0.93 | 0.93 | 0.93 |
| `lead_crunch` | 8.28 | 2.09 | 1.31 | 2.09 | 2.09 | 2.02 | 2.08 | 2.10 |
| `pad_silk` | 6.54 | 1.49 | 4.53 | 1.49 | 1.49 | 1.49 | 1.49 | 1.49 |
| `mega_line` | 2.98 | 3.42 | 6.79 | 3.42 | 3.42 | 3.58 | 3.71 | 3.42 |
| `sci_fi_80s` | 2.03 | 1.70 | 2.29 | 1.70 | 1.70 | 1.68 | 1.67 | 1.70 |
| `leaky_stabs` | 1.46 | 1.61 | 2.74 | 1.61 | 1.61 | 1.60 | 1.56 | 1.83 |
| `filter_bank` | 2.97 | 2.87 | 2.86 | 2.87 | 2.87 | 2.87 | 2.87 | 2.87 |
| `phat_3osc` | 3.21 | 2.46 | 1.45 | 2.46 | 2.46 | 2.46 | 2.51 | 2.46 |
| `horizon_whl` | 3.54 | 1.47 | 5.53 | 1.47 | 1.47 | 1.58 | 1.58 | 1.47 |
| `sweep_12db` | 20.89 | 3.25 | 4.84 | 3.25 | 3.25 | 3.25 | 3.25 | 3.25 |
| `sine_pluck` | 6.03 | 8.54 | 8.27 | 8.54 | 8.54 | 3.75 | 4.40 | 8.54 |
| `ag_blip_saw` | 5.28 | 5.31 | 5.31 | 5.31 | 5.31 | 5.31 | 5.31 | 5.31 |
| `ag_blip_square` | 3.29 | 3.29 | 3.29 | 3.29 | 3.29 | 3.29 | 3.29 | 3.29 |
| `ag_zap_saw` | 8.99 | 9.30 | 14.17 | 9.30 | 9.30 | 9.30 | 9.30 | 9.30 |
| `ag_supersaw_0` | 11.73 | 6.07 | 6.07 | 6.07 | 6.07 | 6.07 | 6.07 | 6.07 |
| `ag_supersaw_3` | 6.84 | 5.56 | 5.56 | 5.56 | 5.56 | 5.56 | 5.56 | 5.56 |
| `ag_supersaw_10` | 4.97 | 4.93 | 4.93 | 4.93 | 4.93 | 4.93 | 4.93 | 4.93 |
| **mean of 17** | **6.110** | **3.782** | **4.954** | **3.782** | **3.782** | **3.510** | **3.559** | **3.795** |

| Comparison | Mean | Reading |
|---|---|---|
| a to b | 6.110 to 3.782 | `main` is better than legacy by 2.33 |
| b to c | 3.782 to 4.954 | flip batch 2 is worse by 1.17 |
| b to p1452 | equal on 17 of 17 | no clip plays SUPER 2..4 (the Super Saw clips are wave 0), so the guard cannot see this change |
| b to p1448 | equal on 17 of 17 | #1448 does not change the default: it acts only under `--synth-filter-drive` |
| b+drive to p1448+drive | 3.510 to 3.559 | with the switch on, the chip units score 0.05 worse than the current drive input; `sine_pluck` 3.75 to 4.40 |

Note: #1448 was described to this run as a default change. Its diff, its decision D1448 and these renders say it is not.

## 3. Level detail

Presence (1.5 to 3 kHz), emulator minus hardware, dB:

| Clip | a | b | c | p1452 | p1448 | b+drive | p1448+drive | b+legacy unison weights |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `lead_smooth` | -16.0 | -1.4 | -9.5 | -1.4 | -1.4 | -1.4 | -1.4 | -1.4 |
| `lead_crunch` | -14.9 | +3.7 | +1.6 | +3.7 | +3.7 | +3.1 | +2.8 | +3.7 |
| `pad_silk` | +12.3 | +1.4 | +8.1 | +1.4 | +1.4 | +1.4 | +1.4 | +1.4 |
| `mega_line` | -0.1 | -4.8 | -10.5 | -4.8 | -4.8 | -5.2 | -5.2 | -4.8 |
| `sci_fi_80s` | +1.9 | -0.8 | +1.1 | -0.8 | -0.8 | -0.9 | -0.9 | -0.8 |
| `leaky_stabs` | +2.1 | +1.9 | -2.3 | +1.9 | +1.9 | +1.9 | +1.9 | +2.1 |
| `filter_bank` | -3.5 | -2.1 | -2.4 | -2.1 | -2.1 | -2.1 | -2.1 | -2.1 |
| `phat_3osc` | +3.6 | +2.8 | -2.4 | +2.8 | +2.8 | +2.8 | +2.8 | +2.8 |
| `horizon_whl` | -4.9 | -0.1 | -8.8 | -0.1 | -0.1 | +0.2 | +0.2 | -0.1 |
| `sweep_12db` | -25.4 | -5.6 | -4.6 | -5.6 | -5.6 | -5.6 | -5.6 | -5.6 |
| `sine_pluck` | -19.3 | -29.0 | -20.8 | -29.0 | -29.0 | -8.9 | -3.1 | -29.0 |
| `ag_blip_saw` | +0.1 | +0.0 | +0.0 | +0.0 | +0.0 | +0.0 | +0.0 | +0.0 |
| `ag_blip_square` | +0.1 | +0.1 | +0.1 | +0.1 | +0.1 | +0.1 | +0.1 | +0.1 |
| `ag_zap_saw` | -1.4 | -3.2 | +1.8 | -3.2 | -3.2 | -3.2 | -3.2 | -3.2 |
| `ag_supersaw_0` | +5.3 | +2.8 | +2.8 | +2.8 | +2.8 | +2.8 | +2.8 | +2.8 |
| `ag_supersaw_3` | +1.4 | -0.8 | -0.8 | -0.8 | -0.8 | -0.8 | -0.8 | -0.8 |
| `ag_supersaw_10` | +0.2 | +0.0 | +0.0 | +0.0 | +0.0 | +0.0 | +0.0 | +0.0 |

RMS, emulator minus hardware, dB (lesson clips fix no absolute level):

| Clip | a | b | c | p1452 | p1448 | b+drive | p1448+drive | b+legacy unison weights |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `lead_smooth` | -6.6 | -3.4 | -2.2 | -3.4 | -3.4 | -3.4 | -3.4 | -3.4 |
| `lead_crunch` | +5.6 | +0.1 | +2.4 | +0.1 | +0.1 | +3.9 | +3.1 | -2.9 |
| `pad_silk` | -11.4 | -2.4 | -2.1 | -2.4 | -2.4 | -2.4 | -2.4 | -2.4 |
| `mega_line` | -18.5 | -1.2 | -1.5 | -1.2 | -1.2 | +1.1 | +1.1 | -1.2 |
| `sci_fi_80s` | -0.6 | +1.7 | +2.0 | +1.7 | +1.7 | +7.8 | +7.8 | +1.7 |
| `leaky_stabs` | +8.1 | -6.8 | -2.7 | -6.8 | -6.8 | -4.9 | -5.4 | -9.7 |
| `filter_bank` | +4.0 | -5.6 | -5.3 | -5.6 | -5.6 | -5.6 | -5.6 | -5.6 |
| `phat_3osc` | +12.1 | -4.7 | -0.8 | -4.7 | -4.7 | -3.6 | -4.3 | -7.7 |
| `horizon_whl` | -2.2 | -1.7 | -2.0 | -1.7 | -1.7 | -1.7 | -1.7 | -1.7 |
| `sweep_12db` | +19.0 | +5.6 | +5.5 | +5.6 | +5.6 | +5.6 | +5.6 | +5.6 |
| `sine_pluck` | +2.1 | +0.2 | -0.8 | +0.2 | +0.2 | +2.7 | +2.6 | +0.2 |
| `ag_blip_saw` | -3.2 | -11.3 | -11.3 | -11.3 | -11.3 | -11.3 | -11.3 | -11.3 |
| `ag_blip_square` | +0.2 | -11.2 | -11.2 | -11.2 | -11.2 | -11.2 | -11.2 | -11.2 |
| `ag_zap_saw` | -4.6 | +7.0 | +1.9 | +7.0 | +7.0 | +7.0 | +7.0 | +7.0 |
| `ag_supersaw_0` | -17.6 | -8.1 | -8.1 | -8.1 | -8.1 | -8.1 | -8.1 | -8.1 |
| `ag_supersaw_3` | -10.0 | -4.0 | -4.0 | -4.0 | -4.0 | -4.0 | -4.0 | -4.0 |
| `ag_supersaw_10` | -9.3 | -5.3 | -5.3 | -5.3 | -5.3 | -5.3 | -5.3 | -5.3 |

## 4. Clips worse on flip batch 2 than on main (c against b)

One batch 2 opt-out at a time on the branch. All twelve together give `main`'s scores on all 11 Part A clips, so the 50 commits the branch is behind `main` do not explain any difference.

| Clip | b | c | Switch | Score with it off |
|---|---:|---:|---|---:|
| `horizon_whl` | 1.47 | 5.53 | `--legacy-synth-filter-law` | 1.54 |
| `lead_smooth` | 0.93 | 4.27 | `--legacy-synth-filter-law` | 0.93 |
| `mega_line` | 3.42 | 6.79 | `--legacy-synth-filter-law` | 3.22 |
| `pad_silk` | 1.49 | 4.53 | `--legacy-synth-filter-law` | 1.49 |
| `sweep_12db` | 3.25 | 4.84 | `--legacy-synth-filter-law` | 3.24 |
| `sci_fi_80s` | 1.70 | 2.29 | `--legacy-synth-filter-law` | 1.70 |
| `leaky_stabs` | 1.61 | 2.74 | `--legacy-synth-unison-sync` | 1.70 |
| `ag_zap_saw` | 9.30 | 14.17 | cutoff factor (`ag_synth` patched locally, not committed) | 9.30 |

| Switch | What the LLE or firmware says | Why the clip can still get worse |
|---|---|---|
| Cutoff factor 1.0 | The chip applies no per type or per wave factor: LP12, LP24, HP and BP within 1.7 dB rms of the LLE at 1.0, against up to 7.1 dB with the fitted factors ([synth-cutoff-factors-vs-lle](synth-cutoff-factors-vs-lle.md)) | The fitted factors were fitted on these clips. What else in the chain they compensate is not traced. Owner accepted the gap (D121) |
| Unison sync | An LLE run shows ANALOG voices start in phase; envelope error 3.4 dB to 0.47 dB on one square note ([synth-unison-phase](synth-unison-phase.md), EMPIRICAL) | Not traced. No hardware recording of the onset |

The other ten switches move none of the seven Part A clips above by more than 0.07.

## 5. Clips worse on main than on legacy (b against a)

One `--legacy-*` opt-out at a time, all 71 names found in `crates/`, on `main`, on the three Part A clips. The table lists the largest movers; smaller ones (under 0.5 of score, among them `--legacy-fx-ports`, `--legacy-mod-call-rate`, `--legacy-reverb` and `--legacy-synth-settled-rates`) are in the JSON.

| Clip | a | b | Switch | Score with it off | Against LLE or firmware |
|---|---:|---:|---|---:|---|
| `sine_pluck` | 6.03 | 8.54 | `--legacy-mod2` | 4.68 | The firmware Mod 2 (D163) replaces the engine chorus. Known drift, [D179](../decisions/D179-the-synth-sineplk-clip-drift-473-to-748-is-the-d163-mod-2.md), status proposed: no hardware CHOR 5 recording |
| `mega_line` | 2.98 | 3.42 | `--legacy-mod2` | 0.85 | Same port (D163, parameter words checked against the ARM harness). Why the clip prefers the old chorus is not traced |
| `mega_line` | | | `--legacy-fixed-osc-ctrl` or `--legacy-synth-fw-osc-ctrl` | 2.95 | Firmware Osc Ctrl law. Not traced on this clip |
| `leaky_stabs` | 1.46 | 1.61 | `--legacy-synth-ladder-law` | 1.16 | Ladder24 pole and rate are VERIFIED (D363); the EMPIRICAL P rows were fitted on the older structure |
| `leaky_stabs` | | | `--legacy-synth-ladder-rate`, `--legacy-synth-ladder-step` | 1.26, 1.29 | Same |
| `leaky_stabs` | | | `--legacy-synth-knob-words`, `--legacy-synth-fw-env-law-ladder` | 1.45, 1.46 | Firmware knob words and D1302 envelope law |
| `ag_zap_saw` | 8.99 | 9.30 | `osc_pre_filter=0` | 6.18 | The 0.25 constant ahead of the filter is VERIFIED; accepted D22 exception (D363) |
| `ag_blip_saw` | 5.28 | 5.31 | none tried | | 0.03, lesson clip with no level reference |

## 6. Unison weights (the #1314 explanation)

On current `main`, `--legacy-synth-unison-weights` moves the RMS of `lead_crunch` from +0.1 to -2.9 dB, `leaky_stabs` from -6.8 to -9.7 and `phat_3osc` from -4.7 to -7.7. That is the level difference on the three clips named for #1314. The score barely sees it (`leaky_stabs` 1.61 to 1.83 with the old weights, the others within 0.01) because the band deltas are level free.

## Implications

- Flip batch 2 fails the D22 mean on these clips, almost entirely through the cutoff factor, with unison sync adding `leaky_stabs`. Both follow the LLE.
- The guard is blind to #1452 and, at default, to #1448.
- `main` is at 3.782, above the 3.4947 and 3.5712 recorded for #1314. `main` has moved since; this run does not bisect it. The largest Part A difference from the `a58ec688` record is `sweep_12db`, 1.69 to 3.25.

## Follow-ups

- Bisect `sweep_12db` 1.69 to 3.25 between `a58ec688` and `main`.
- Give `ag_synth` the engine's `FirmwareOptions` so lesson clips follow the default without hand written keys.
- A hardware clip of a SUPER 2..4 program, and of a driven pluck.
