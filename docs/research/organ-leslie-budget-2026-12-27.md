# Organ and Leslie firmware paths against the 0.8 ms budget: what still keeps each one opt-in

- **Checked:** 2026-12-27
- **Sources (local, never committed):** `main` at `0c1d3139`, release `ns4 bench`, OS v1.66 update file (`NS4_WAVE_TABLES`), `valgrind --tool=callgrind`. Earlier work: [fw-leslie-speed](fw-leslie-speed.md), [organ-farfisa-bass](organ-farfisa-bass.md) s17 to s28, [organ-row9-status](organ-row9-status.md), [D1489](../decisions/D1489-bass-real-time-uses-the-fx-pool.md), [D1827](../decisions/D1827-b3-firmware-scanner-by-default-with-an-os-update-file.md).
- **Question:** for [audio-remaining](audio-remaining.md) rows 9 and 16, can any of these paths be made cheaper without changing a bit, and does any now fit the budget and qualify as a default?

## 1. Block time

4 vCPU Xeon 2.1 GHz cloud VM, shared. 9 interleaved runs, 2,000 blocks of 128 frames. Median of the runs, ms per block: mean for the unpaced columns and the paced column. "Auto" is the worker pool the app and plugin use on Windows and Linux (D1164). "no workers" is one core. EMPIRICAL (run). Output hashes are the same across all runs of a scenario.

| `ns4 bench --scenario` | no workers | auto | auto, `--paced` |
|---|---:|---:|---:|
| `typical` (no firmware organ stage, no Leslie) | 1.29 | 0.72 | 0.94 |
| `organ-b3-vibrato` (default B3, vibrato C3) | 1.05 | 0.70 | 0.95 |
| `organ-b3-scanner-only` (the default with the update file, D1827) | 1.01 | 0.71 | 0.95 |
| `organ-leslie` | 1.29 | 0.82 | 1.16 |
| `organ-b3-fast` | 1.13 | 0.90 | 1.20 |
| `organ-b3` | 1.84 | 1.66 | not run |
| `organ-b3-exact` | 1.80 | 1.61 | not run |
| `organ-bass-off` | 1.13 | 0.77 | 1.06 |
| `organ-bass-fast` | 1.29 | 0.76 | 1.13 |
| `organ-bass` (exact) | 1.68 | 1.56 | not run |
| `organ-farfisa` | 1.10 | 0.82 | 1.12 |

The one core column is noisy: `typical` reads 1.29 mean there with a lowest p50 of 0.85, so differences under about 0.3 ms are not resolved in it.

## 2. Instructions in `process_block`

callgrind, 200 blocks plus warm up, `--toggle-collect='*Stage4Engine*process_block*'`. Deterministic for one binary, unlike the times above. Not counted: `organ-bass` (exact) and `organ-b3-exact`.

| Scenario | G instructions | against its base |
|---|---:|---:|
| `typical` | 4.12 | base |
| `organ-b3-vibrato` | 4.14 | +0.3 % |
| `organ-b3-scanner-only` | 4.33 | +4.7 % on `organ-b3-vibrato` |
| `organ-leslie` | 5.15 | +25 % |
| `organ-b3-fast` | 5.26 | +27 % |
| `organ-b3` | 6.93 | +68 % |
| `organ-bass-off` | 4.91 | +19 % |
| `organ-bass-fast` | 5.06 | +3.1 % on `organ-bass-off` |
| `organ-farfisa` | 4.83 | +17 % |

In the by-function profiles of the organ and Leslie scenarios the default firmware reverb on 40-bit arithmetic (`fw_rvbm_flat::wrapper_wide`) is the first or second entry, and it is not an organ path. PR #1775 (open) proposes f32 for it; it is not touched here.

## 3. The B3 vibrato scanner and the budget

The scanner is not what puts that scenario over: it is the default since D1827, adds 4.7 % instructions, and reads 0.71 ms with workers against 0.70 ms without it. The scenario is over 0.8 ms paced (0.95) and on one core because the preset is (0.94 and 1.29 with no organ stage at all). Nothing in the scanner can close that.

## 4. Verdicts

No new speed up was made for these paths: the B3, Bass and Farfisa routines and the Leslie are already hand written equations (D296, D299, D302 and the 2026-12-26 work), and the earlier notes found dead ends: unrolling (measured) and SIMD (estimated, not built) on the straight line Bass and Farfisa routines ([organ-farfisa-bass](organ-farfisa-bass.md) s20), `target-cpu=native` on the Bass ([D1489](../decisions/D1489-bass-real-time-uses-the-fx-pool.md)). Two levers remain open:

- Exact Bass: generator and processor on two threads ([organ-farfisa-bass](organ-farfisa-bass.md) s27; D1489 records it as open). Not built; the gain of about 0.25 to 0.3 ms is ASSUMED, and s27 expects it to reach the unpaced case only, with no margin.
- Leslie: `-Ctarget-cpu=x86-64-v3` read about 10 % off a call on 2026-12-24, before the equations ([fw-leslie-speed](fw-leslie-speed.md)). Not done: releases target the baseline CPU.

The top entries of the profiles are the routines themselves. No default changes.

Costs are differences of the `auto` means of s1. [audio-remaining](audio-remaining.md) row 6 quotes +0.52 ms (B3 processor) and +0.15 ms (Leslie) on another basis: one core, lowest p50 ([organ-row9-status](organ-row9-status.md)).

| Path | Cost over the preset (auto / paced) | State against the firmware or LLE | What is missing for a default |
|---|---|---|---|
| Leslie (`--leslie firmware`) | +0.10 / +0.22 ms | port bit exact; drive colour open on 4 to 5 programs ([organ census](organ-census-2026-12-26.md) s4) | CPU on the reference machine (0.771 ms mean without it on the owner's PC, so about 0.03 ms is free: `main` at `d89ca1f5`, relayed and not re-run, recorded in the 2026-12-24 section of [fw-leslie-speed](fw-leslie-speed.md)); the Leslie drive level |
| B3 processor, exact | +0.94 ms / not run | bit exact; no better than the scanner sections against the LLE (D1827: 0.87 against 0.31 dB, rotary off; 4.59 against 4.61 as programmed) | CPU, and a measured gain |
| B3 processor, fast | +0.18 / +0.26 ms | -121.7 dB from exact (D1234) | the same |
| Bass, fast | +0.04 / +0.19 ms (-0.01 / +0.07 on `organ-bass-off`) | firmware routines; no hardware clip of a Bass program | a default needs the owner (D1489 accepts the pacing only) |
| Bass, exact | +0.84 ms / not run | bit exact | CPU (D1489); the two thread pipeline of [organ-farfisa-bass](organ-farfisa-bass.md) s27 is open and unbuilt |
| Farfisa | +0.10 / +0.18 ms | -1.3 and +0.0 dB level, 1.4 and 2.1 dB colour under `--organ-level chain` ([tab law](organ-farfisa-tab-law.md) s3) | CPU; `chain` moves B3 away from the LLE ([validation](organ-optin-lle-validation.md) s2), so the Farfisa needs its own level switch first |

## Implications

- Rows 9 and 16 stay opt-in. The budget also fails for the preset itself when paced on this host, so this host cannot certify any path; it can only compare them.
- On a machine where `typical` has headroom of 0.2 ms paced, Bass fast and Farfisa would be the first candidates.

## Follow-ups

1. Measure `typical`, `organ-leslie`, `organ-bass-fast` and `organ-farfisa` with `--fx-workers auto --paced` on the reference machine.
2. Give the Farfisa bus its own level law, then re-run its LLE comparison.
3. Re-measure after the reverb precision change (#1775), which moves the base of every scenario.
