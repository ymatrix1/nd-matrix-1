---
# ns4-bxk4
title: 'A:29 kick ring is lower and dies far slower than in the LLE'
status: todo
type: bug
priority: normal
created_at: 2026-12-29T03:00:00Z
updated_at: 2026-12-29T03:00:00Z
parent: ns4-lle1
---

## Context
Split from `ns4-p3gt` (issue 940). [boxxx-kick-layer-b](../docs/research/boxxx-kick-layer-b.md) section 4: layer A rings at 40.1 Hz native against 41.7 Hz in the LLE (pole reading of the Ladder24 stage, `ASSUMED`), and decays far slower (+7 to +25 dB over 250 ms). Measured at `0c1d3139`; not rechecked.

## Higher Goal
The A:29 kick matches the firmware.

## Acceptance Criteria
- [ ] Ladder24 loop probed against the LLE with a ping at resonance 0.85 and a low cutoff
- [ ] The difference in pitch and decay has a named, verified cause

## Out of Scope
Tuning constants by ear.

## Summary of Changes

Not started.
