# Causes of the large census gaps on `df9a4ac2`

- **Checked:** 2026-12-27, OS v1.66, `main` @ `df9a4ac2`, release builds, Linux x86_64. Single layer runs and the filter ablation used `main` @ `064c7b09`.
- **Sources (local, never committed):** `Nord Stage 4 Factory Restore RevK v1.66.ns4b`, v1.66 chip images, `tools/lle_full_census.py`, `tools/lle_census_variants.py`, `lle_layer_solo` with `tools/lle_layer_parity.py`, `lle_census_native --ablate filter`. Data (numbers and program names): [census-2026-12-27b-gaps.csv](data/census-2026-12-27b-gaps.csv); scores are those of `data/census-2026-12-27b.csv`, the output filter run is `data/census-2026-12-27b-aa.csv` and the switch renders are `data/census-2026-12-27b-switches.csv` (all three added with the census rerun, pull request 1950).
- **Question:** for each program with a score of 3 or more, which side of the chain is it on, and what closes it (bean `ns4-g18t`)?

All numbers are **EMPIRICAL**. A switch that closes a gap says where to look. It is not hardware evidence, and no default changes here.

## 1. Count

The census has 37 large gaps. One, `Favorite Video` (B), is an oracle artifact: it drops from 3.60 to 2.48 with `NS4_LLE_OUTPUT_AA=1` (`data/census-2026-12-27b-aa.csv`) ([lle-output-alias](lle-output-alias.md)). The other 36:

| Cause | Programs | Meaning |
|---|---:|---|
| Ported switch closes it | 14 | includes opt-outs of defaults (`--legacy-piano-fx1`), which argue against nothing without a clip |
| OS update file alone | 11 | the census renders without `NS4_WAVE_TABLES`; the user's file closes it |
| P table rows (`--synth-p oracle` or `verified`) | 6 | diagnostic only: the per wave P rows are not a ported default. Blocker: the ARM values of those rows |
| No switch | 5 | section 3 |

"Closes": the score ends under 3 and improves by at least 1. The OS file is tried first, then the single switch with the lowest score (all with the file present). Every one of the 36 is already outside a limit with effects off, so none is an effects-only gap. The `side` column of the CSV says `source` except where section 3 names another side.

## 2. Gaps of the earlier list

| Program | Earlier state | Now |
|---|---|---|
| TapePiano AT (C) | flat LP+HP stage, open | 1.55. The flat stage was the harness ([lle-output-alias](lle-output-alias.md)) |
| Favorite Video (B) layer C | same patch | closes with the output filter |
| Silent Upright (F) | band pass rate | 1.50 |
| Clean Marimba AT (F), Bubbles Mk I (A) | effects side | under 1 |
| Unclocked Pad (F) | cutoff law | `--synth-fw-filter` (6.43 to 2.42) |
| PineScape Synth (E) | layers not traced | `--synth-noise-row-oracle` (3.83 to 2.77), an oracle row switch |
| Helium Whl (E) | not traced | P table rows (4.03 to 2.30) |
| Wah EP Ondre J (E) | not traced | `--legacy-piano-fx1` (3.60 to 2.17), the opt-out of D1486 |
| Solo n Walk B3 (B) | not traced | the OS file and `--firmware-all` take it to 1.88 |

## 3. The five with no switch

Layer levels: `lle_layer_parity.py report`, note 60, velocity 100, effects on. Residual is native minus LLE minus the 10.55 dB host offset (ASSUMED for a post stage piano).

| Program | Score | What the runs show | Side | Blocker / next step |
|---|---:|---|---|---|
| Big Felt Pad Whl (E) | 8.40 | Piano alone is silent in the LLE (native -26.9 dB). Synth A +4.8 dB, B (Analog, LP24) +19.5 dB, C -11 dB at -78 dB | LLE (piano), source (layer B) | Find why the post stage does not sound `Royal Grand 3D XL` (`ns4-pw29`); trace layer B's LP24 voice |
| Breath Pad (E) | 4.30 | Each layer alone is within 3 dB. Together the LLE is 7.5 dB under the power sum of its layers (native 2.4 dB over) | LLE: the layers interact in the oracle | Two sample layers plus one synth layer in one run: compare the SY and tone frames against the solo runs |
| Piano Soft Orch (C) | 3.88 | LLE piano: -32.5 dB alone, -32.4 dB in the program. Native: -26.6 dB alone, -18.0 dB in the program, while the program without its piano is -55.5 dB. Apart from the synth layers being off, the two program files differ in `section_enable_i` and `scene_1_mask` only | native: its piano depends on the synth section; the firmware's does not | Compare the native piano layers that sound with scene mask `112` and with `0`, against the ARM's layer on rule (`ns4-pw29` owns this program) |
| Amped Phase Clav (D) | 3.42 | Tail: native minus LLE +34 dB with effects, +70 dB with effects off, where the LLE render holds nothing after the note off | tail | Check that the LLE dry run releases at all before reading the native release against it |
| Slow Octaves (E) | 3.27 | Sample layers A and C -2.2 dB, B (`SwingStr Leg Soft`) +10.6 dB. `--ablate filter` leaves the program's dry gap at 17.3 dB (17.4 dB): the high pass is not the cause | source: layer B's sample level | Compare the SY's frames for that file with the native decoder (`sy_frame_compare`) |

Nothing was ported: none of the five is settled by the firmware.

## Implications

- Of the bean's earlier unknown list, none is left without a side.
- Two of the five open gaps are on the oracle (Big Felt Pad Whl's piano, Breath Pad's sum), so they say nothing about the native core yet.
- The Piano Soft Orch difference is the one that points at a native behaviour.

## Follow-ups

1. The next steps of section 3.
2. Check the ARM for the P rows that close six programs.

## Reproduce

```bash
uv run python tools/lle_full_census.py run --work W --lle-dir DIR --backup BK.ns4b --jobs 4
uv run python tools/lle_census_metrics.py measure --work W --out census.csv
uv run python tools/lle_census_variants.py --work W --backup BK.ns4b --wave-tables OS-CONTAINER --out switches.csv   # the committed run was restricted to the large gaps
target/release/lle_layer_solo BK.ns4b "Program/Bank E/Slow Octaves.ns4p" S --ticks 14000 --event 1500:on:60:100 --event 9500:off:60
uv run python tools/lle_layer_parity.py run --work S --lle-dir DIR --ticks 14000 --note 60 --on 1500 --off 9500
uv run python tools/lle_layer_parity.py report --work S --on 1500 --off 9500
```
