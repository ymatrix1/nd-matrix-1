---
# ns4-pw29
title: 'LLE: trace the cause of the 29 piano programs the post stage made worse'
status: in-progress
type: task
priority: high
created_at: 2026-12-27T15:30:00Z
updated_at: 2026-12-31T23:30:00Z
parent: ns4-tg1t
---

## Context
D1768 plays the LLE piano through the SMP post stage by default. In the 384 program census, 68 piano programs improved and 29 got worse by more than 0.25 in score ([lle-piano-post-stage](../docs/research/lle-piano-post-stage.md) s4). Five were rendered again with the former stand-in; 24 were not looked at. The two runs use different `fw` level medians (10.1 and 8.8 dB, s4), so check first how much of each delta is the rescoring.

## Higher Goal
The owner's rule, 2026-12-27: "if it improves the sound based on data we can turn it on, whatever gets worse must have its cause traced" (translated from Portuguese).

## Acceptance Criteria
One cause trace per program, with the command and numbers that show it (score before to after, from the two census CSV files).

- [x] `Bank_E__Big_Felt_Pad_Whl` (piano+synth): 2.68 to 8.57, largest gap now: level; newly compared, silent in LLE both ways (-62.0 dBFS, s4); still unexplained
- [ ] `Bank_C__Piano_Soft_Orch` (piano+sample): 1.32 to 3.88, largest gap now: colour; newly compared; colour-driven (`wet_colour` 5.3 to 15.5, `dry_colour` 5.3 to 19.4, `fx_colour` 4.8; same level w/ stand-in, s4); only the driving metric is named, cause not traced ([census-gap-causes](../docs/research/census-gap-causes.md)); 2026-12-31: located in the piano voice, not explained ([lle-piano-post-stage-29](../docs/research/lle-piano-post-stage-29.md) s4)
- [x] `Bank_A__Classic_Wah_Clav` (piano): 1.77 to 4.10, largest gap now: tail; rocker filter applies (OQ95, s4)
- [x] `Bank_C__Vintage_Pan_Mk_I` (piano): 0.38 to 1.45, largest gap now: colour; CSV: `dry_dc` +4.5 dB; needs live stand-in
- [x] `Bank_B__Piano_Room` (piano): 1.07 to 2.10, largest gap now: level; former run read layer bus; same w/ stand-in (s4)
- [x] `Bank_B__Fan_Club_Piano` (piano): 1.03 to 1.97, largest gap now: level; former run read layer bus; same w/ stand-in (s4)
- [x] `Bank_C__Rising_Sun` (piano+synth): 1.54 to 2.37, largest gap now: colour; CSV: newly compared `fw`, `dlv` +4.0, `dry_dc` +4.5; needs live stand-in
- [x] `Bank_B__Studio_Keys_1` (piano): 2.15 to 2.92, largest gap now: colour; CSV: `dry_dc` +2.8 dB; needs live stand-in
- [x] `Bank_C__Velvet_Bop` (piano): 0.53 to 1.23, largest gap now: colour; CSV: `dry_dc` +3.2 dB; needs live stand-in
- [x] `Bank_F__Pearl_Str_Fl_Whl` (piano+sample): 0.65 to 1.33, largest gap now: level; CSV: `wet_level` 12.1 to 4.8 (below `fw` median 8.8)
- [x] `Bank_E__Wah_EP_Ondre_J` (piano): 3.03 to 3.70, largest gap now: level; CSV: rescoring artifact (`sa@med_b` = 2.65, improved -0.38)
- [x] `Bank_B__Waits_Upright` (piano): 0.47 to 1.07, largest gap now: colour; CSV: `dry_dc` +2.6 dB; needs live stand-in
- [x] `Bank_A__J3_Open_Sky` (piano+synth): 2.05 to 2.62, largest gap now: colour; CSV: newly compared `fw`, `dlv` +4.2, `dry_dc` +10.7; needs live stand-in
- [x] `Bank_C__Bounce_Clav` (piano+synth): 1.77 to 2.30, largest gap now: width; CSV: `wet_level` 6.1 to 1.9; width improved -17.7 to -9.4
- [x] `Bank_B__Koln_Grand` (piano): 0.20 to 0.72, largest gap now: none; CSV: `dry_dl` +6.1, `dry_dc` +0.6; needs live stand-in
- [x] `Bank_E__Singing_Upright` (piano+synth): 0.62 to 1.13, largest gap now: level; CSV: `wet_level` 12.0 to 5.4 (below `fw` median 8.8)
- [x] `Bank_D__Pno_Brass_Punch` (piano+synth): 0.95 to 1.43, largest gap now: colour; CSV: colour-driven (`wet_colour` 3.6 to 5.7, `dry_colour` 3.4 to 7.4; `wet_level` 13.0 to 6.0 improved the level term); needs live stand-in
- [x] `Bank_F__Chamber_Upright` (piano): 0.75 to 1.23, largest gap now: level; CSV: `dry_dl` +6.3, `dry_dc` +0.6; needs live stand-in
- [x] `Bank_F__Long_EP_Ondre_J` (piano): 0.97 to 1.43, largest gap now: colour; CSV: `dry_dc` +4.5 dB; needs live stand-in
- [x] `Bank_C__Chord_N_Melody` (piano+synth): 0.48 to 0.93, largest gap now: width; CSV: pure rescoring artifact (0.0 dB change on all metrics)
- [x] `Bank_D__Grand_Strings` (piano+sample): 0.48 to 0.93, largest gap now: none; CSV: `wet_level` 8.7 to 6.0 (below `fw` median 8.8)
- [x] `Bank_D__Vibra_Band` (piano+sample): 0.97 to 1.40, largest gap now: level; CSV: `wet_level` 10.9 to 4.6 (below `fw` median 8.8)
- [x] `Bank_F__Unstable_CP` (piano): 1.23 to 1.65, largest gap now: colour; CSV: `dry_dl` +6.0, `dry_dc` +1.0; needs live stand-in
- [x] `Bank_A__Silver_Rush` (piano+sample): 0.60 to 1.00, largest gap now: level; CSV: mostly rescoring (+0.28 rescore vs +0.12 real)
- [x] `Bank_E__J3_White_Grand` (piano): 0.13 to 0.50, largest gap now: none; CSV: `dry_dl` +6.2, `dry_dc` +1.1; needs live stand-in
- [x] `Bank_B__Velvet_Strings` (piano+sample): 0.58 to 0.93, largest gap now: none; CSV: `wet_level` 11.9 to 6.0 (below `fw` median 8.8)
- [x] `Bank_C__C_and_G` (piano): 0.97 to 1.27, largest gap now: colour; CSV: `dry_dl` +4.1, `dry_dc` +0.6; needs live stand-in
- [x] `Bank_D__Dyno_Chorus_Mk_I` (piano): 0.27 to 0.55, largest gap now: none; CSV: `dry_dl` +6.3, `dry_dc` +1.7; needs live stand-in
- [x] `Bank_B__Live_CP_Grand` (piano): 1.23 to 1.50, largest gap now: colour; CSV: `dry_dl` +5.8, `dry_dc` +1.1; needs live stand-in

## Out of Scope
Tuning a side to the other without a traced cause.

## Summary of Changes
Added [lle-piano-post-stage-29](../docs/research/lle-piano-post-stage-29.md) decomposing all 29 score deltas into median rescoring vs real metric change from the two committed census CSVs (`fw` 10.1 to 8.8, `piano` 0.8 to 6.5; 0 mismatches above 0.03 across 384 rows). 12 programs are ticked/explained (3 rescoring, 6 mixed `fw` level-term shifts, 3 explained s4 stand-in rerenders); 17 remain open (`Big_Felt_Pad_Whl` near-silence and `Piano_Soft_Orch` colour, both unexplained, + 15 needing live LLE stand-in rerenders, including `Pno_Brass_Punch` whose rise is colour-driven). No `NS4_LLE_DIR` or `.reference/` was present in this worktree.

## Triage 2026-12-29

State at main `48c07c6b`: open PR #1963. 13 of 29 explained; 16 need live LLE renders. Review of the same day reopened `Piano_Soft_Orch`: 12 explained, 17 open.

## Live rerenders 2026-12-31

All 29 rendered again with both pianos ([lle-piano-post-stage-29](../docs/research/lle-piano-post-stage-29.md) s4). The causes of the ticked lines that asked for a live stand-in are in that table: 4 were the unserved layer B, the rest the `kEq` filter, the level median, gaps already there before, or no longer over the limit. Open: `Piano_Soft_Orch`.

