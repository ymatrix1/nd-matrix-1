---
# ns4-shrk
title: 'Shoreline Whl (A:18) missing kick: filter envelope sweep'
status: in-progress
type: task
priority: high
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
Owner report: A:18 lacks the kick the hardware plays in the z0UQuhlwkWI video (A:18 starts at 202 s).

## Higher Goal
Make the fast synth engine sound like the firmware on the factory programs.

## Acceptance Criteria
- [x] Cause found with evidence: default filter envelope sweeps 96 semitones, firmware 127 ([shoreline-kick-env-law](../docs/research/shoreline-kick-env-law.md)).
- [x] Opt-in `--synth-fw-env-law-ladder` with tests that fail without it.
- [x] D22 guard, reported on pull request 1302: 17 clip mean 3.5047 to 3.5006.
- [x] Owner listening: the kick is there in the full mix render with the flag (`shoreline_depois`, chat, 2026-12-23).
- [x] Owner default decision: flip if validated against the firmware (chat, 2026-12-23); envelope depth supported by the oracle on 19 conclusive layer A runs (15 within 1 semitone); 12 inconclusive, 3 not run.
- [x] Decision file D1302.
- [ ] Root cause of the LP12 / LP24 clip regressions of the full law.

## Out of Scope
The D210 sustain law and the LP12 / LP24 filters.

## Summary of Changes
`SynthLayer::fw_env_law_ladder`, render option and `program_sweep` flag, tests, spec s4.7, research note.

2026-12-26 sweep: left: root cause of the LP12 / LP24 regressions. [D1326](../docs/decisions/D1326-synth-env-law-stays-opt-in-after-lle-census.md) blames the fitted cutoff factors only in part and OQ57 still lists it as open.

2026-12-26: 17 clips with the chip factor and the full envelope law ([pc-bean-items](../docs/research/pc-bean-items.md) s1). The law alone makes `lead_smooth`, `pad_silk` and `horizon_whl` worse; with the chip factor it recovers most of `lead_smooth` and `horizon_whl` and overshoots on `pad_silk`. Root cause still open.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Blocked: owner's PC, DAW or private files.** Root cause of the LP12 / LP24 clip regressions, which needs the 17 hardware clips; draft PR 1743 keeps both laws opt-in and has not confirmed the cause.

## Triage 2026-12-29

State at main `48c07c6b`: blocked: hardware or recording. Cause of the LP12 and LP24 clip regressions.
