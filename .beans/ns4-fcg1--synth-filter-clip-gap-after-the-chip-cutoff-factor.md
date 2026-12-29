---
# ns4-fcg1
title: 'Synth filter: hardware clip gap with the chip cutoff factor'
status: in-progress
type: task
priority: high
created_at: 2026-12-24T03:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
The chip applies a cutoff factor of 1.0 (LLE). Flip batch 2 left it opt-in (`--synth-filter-law 1.0`) by the owner's decision of 2026-12-24. On the 12 committed hardware clips the fitted factors score 2.18 and one factor of 1.015 scores 3.36 (D121, lower is better). The gap is not explained.

## Higher Goal
The native core matches the firmware and the instrument at the same time.

## Acceptance Criteria
- [x] Run the 17 clips on the owner's computer with and without `--synth-filter-law 1.0`
- [ ] Find which clips carry the gap and why (cutoff, envelope, oscillator level or Ladder24 level against resonance)
- [ ] Port what the firmware does that explains it, or record why the clips differ from the chip

## Out of Scope
Fitting new per type factors.

## Summary of Changes
2026-12-26 sweep: left: all three boxes. [flip-batch-2-clips-vs-lle](../docs/research/flip-batch-2-clips-vs-lle.md) compared seven of the programs with the LLE only (the envelope law explains part), the clips were not run and part of the gap is unexplained.

2026-12-26 web hunt: nothing public helps this bean ([synth-recordings-web-hunt](../docs/research/synth-recordings-web-hunt.md)). Left: all three boxes.

2026-12-26 (W18), without clips: the LLE supports the cutoff factor together with the envelope law on the factory programs behind the clips, except Leaky Stabs II, which neither switch moves ([synth-filter-law-env-census-w18](../docs/research/synth-filter-law-env-census-w18.md)). Why the Mega Line clip prefers the fitted value stays unexplained; all three boxes need the clips.

2026-12-26: the 17 clips ran on the owner's computer with and without `--synth-filter-law 1.0` (mean 3.948 to 4.878, lower is better). The loss sits in six LP12 / LP24 clips; Ladder24 and band-pass clips move by 0.22 or less ([pc-bean-items](../docs/research/pc-bean-items.md) s1). The cause is not established: `mega_line` (no filter envelope) is the clearest case left.

2026-12-26 forum pair ([forum-synth-pairs-law-hall-unison](../docs/research/forum-synth-pairs-law-hall-unison.md) s3): on an LP12 pad drone the hardware agrees with the LLE (2.6 and 2.0 dB per harmonic) and with `--synth-filter-law 1.0` (5.2 and 1.9), not with the default (16.9 and 15.8). One layer, one filter type; the 17 clips above disagree on six LP12 / LP24 clips, so it does not settle the cause. Left: boxes 2 and 3; flip is the owner's call (D1712).

2026-12-27 (D1743): both laws stay opt-in. The clip loss is explained, not proven, by velocity, mod wheel and aftertouch the harness assumes ([synth-filter-clip-gap](../docs/research/synth-filter-clip-gap.md)).

## Triage 2026-12-29

State at main `48c07c6b`: blocked: owner. Cause not proven (D1743): velocity and wheel from the video, rerun on the owner's PC.
