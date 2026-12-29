---
# ns4-lspf
title: 'Firmware Leslie within the 0.8 ms block budget, bit identical'
status: in-progress
type: task
priority: normal
created_at: 2026-12-24T00:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
The opt-in firmware Leslie is too expensive to become the default (TD-14, [fw-leslie-speed](../docs/research/fw-leslie-speed.md)).

## Higher Goal
The firmware Leslie can be the default later.

## Acceptance Criteria
- [x] Output bit identical, no default changed, no allocation or lock on the audio path.
- [x] Measured before and after, paced and unpaced, release and PGO, in a research note.
- [ ] A preset with the firmware Leslie within 0.8 ms per 128 frame block.

## Out of Scope
Farfisa and B3 stages; flipping the default; generator changes and hand written equations.

## Summary of Changes
Cold memory fallbacks of the typed port out of line, float-register flush, `ns4 bench --scenario organ-leslie`. Release builds gain about 0.2 to 0.3 ms per block; PGO builds little. Budget not met.

2026-12-26: rotor section as equations (`ns4-swb2`), about 0.03 ms per block (derived); budget still not met.

2026-12-26: whole main body as equations, 5.64 to 3.40 us per call; paced `organ-leslie` still above 0.8 ms on the cloud VM.

2026-12-26 sweep: left: the 0.8 ms preset budget is still not met ([fw-leslie-speed](../docs/research/fw-leslie-speed.md), Result).

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Actionable now.** Profile the organ-leslie preset on current main and cut the largest remaining cost with bit-identical output. Full remainder: The 0.8 ms per 128 frame preset budget is not met.

## Triage 2026-12-29

State at main `48c07c6b`: partial. 0.8 ms preset budget not met.
