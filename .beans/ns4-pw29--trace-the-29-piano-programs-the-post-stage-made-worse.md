---
# ns4-pw29
title: 'LLE: trace the cause of the 29 piano programs the post stage made worse'
status: todo
type: task
priority: high
created_at: 2026-12-27T15:30:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-tg1t
---

## Context
D1768 plays the LLE piano through the SMP post stage by default. In the 384 program census, 68 piano programs improved and 29 got worse by more than 0.25 in score ([lle-piano-post-stage](../docs/research/lle-piano-post-stage.md) s4). Five were rendered again with the former stand-in; 24 were not looked at. The two runs use different `fw` level medians (10.1 and 8.8 dB, s4), so check first how much of each delta is the rescoring.

## Higher Goal
The owner's rule, 2026-12-27: "if it improves the sound based on data we can turn it on, whatever gets worse must have its cause traced" (translated from Portuguese).

## Acceptance Criteria
One cause trace per program, with the command and numbers that show it (score before to after, from the two census CSV files).

- [ ] `Bank_E__Big_Felt_Pad_Whl` (piano+synth): 2.68 to 8.57, largest gap now: level
- [ ] `Bank_C__Piano_Soft_Orch` (piano+sample): 1.32 to 3.88, largest gap now: colour
- [ ] `Bank_A__Classic_Wah_Clav` (piano): 1.77 to 4.10, largest gap now: tail
- [ ] `Bank_C__Vintage_Pan_Mk_I` (piano): 0.38 to 1.45, largest gap now: colour
- [ ] `Bank_B__Piano_Room` (piano): 1.07 to 2.10, largest gap now: level
- [ ] `Bank_B__Fan_Club_Piano` (piano): 1.03 to 1.97, largest gap now: level
- [ ] `Bank_C__Rising_Sun` (piano+synth): 1.54 to 2.37, largest gap now: colour
- [ ] `Bank_B__Studio_Keys_1` (piano): 2.15 to 2.92, largest gap now: colour
- [ ] `Bank_C__Velvet_Bop` (piano): 0.53 to 1.23, largest gap now: colour
- [ ] `Bank_F__Pearl_Str_Fl_Whl` (piano+sample): 0.65 to 1.33, largest gap now: level
- [ ] `Bank_E__Wah_EP_Ondre_J` (piano): 3.03 to 3.70, largest gap now: level
- [ ] `Bank_B__Waits_Upright` (piano): 0.47 to 1.07, largest gap now: colour
- [ ] `Bank_A__J3_Open_Sky` (piano+synth): 2.05 to 2.62, largest gap now: colour
- [ ] `Bank_C__Bounce_Clav` (piano+synth): 1.77 to 2.30, largest gap now: width
- [ ] `Bank_B__Koln_Grand` (piano): 0.20 to 0.72, largest gap now: none
- [ ] `Bank_E__Singing_Upright` (piano+synth): 0.62 to 1.13, largest gap now: level
- [ ] `Bank_D__Pno_Brass_Punch` (piano+synth): 0.95 to 1.43, largest gap now: colour
- [ ] `Bank_F__Chamber_Upright` (piano): 0.75 to 1.23, largest gap now: level
- [ ] `Bank_F__Long_EP_Ondre_J` (piano): 0.97 to 1.43, largest gap now: colour
- [ ] `Bank_C__Chord_N_Melody` (piano+synth): 0.48 to 0.93, largest gap now: width
- [ ] `Bank_D__Grand_Strings` (piano+sample): 0.48 to 0.93, largest gap now: none
- [ ] `Bank_D__Vibra_Band` (piano+sample): 0.97 to 1.40, largest gap now: level
- [ ] `Bank_F__Unstable_CP` (piano): 1.23 to 1.65, largest gap now: colour
- [ ] `Bank_A__Silver_Rush` (piano+sample): 0.60 to 1.00, largest gap now: level
- [ ] `Bank_E__J3_White_Grand` (piano): 0.13 to 0.50, largest gap now: none
- [ ] `Bank_B__Velvet_Strings` (piano+sample): 0.58 to 0.93, largest gap now: none
- [ ] `Bank_C__C_and_G` (piano): 0.97 to 1.27, largest gap now: colour
- [ ] `Bank_D__Dyno_Chorus_Mk_I` (piano): 0.27 to 0.55, largest gap now: none
- [ ] `Bank_B__Live_CP_Grand` (piano): 1.23 to 1.50, largest gap now: colour

## Out of Scope
Tuning a side to the other without a traced cause.

## Triage 2026-12-29

State at main `48c07c6b`: open PR #1963. 13 of 29 explained; 16 need live LLE renders.
