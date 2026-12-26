---
# ns4-p3gt
title: 'Arp and gate pattern position is one step late against the LLE (issue 940)'
status: in-progress
type: bug
priority: high
created_at: 2026-12-26T09:00:00Z
updated_at: 2026-12-26T09:00:00Z
parent: ns4-lle1
---

## Context
[factory-bug-programs-vs-lle-w14](../docs/research/factory-bug-programs-vs-lle-w14.md) section 4.2: the LLE plays pattern position 0 at time 0, the engine one step later. Seen on A:29 (hats against kick), F `Moving Chords`, F `Synth Engine` and, on the default gate path, A:17. Start after PR 1568 (same files).

## Higher Goal
Arpeggio and gate rhythms match the firmware.

## Acceptance Criteria
- [x] A test that fails without the change
- [x] Pattern (step law) and Gate mode take position 0 at the first grid point
- [ ] Check power-on against program load, and KB Sync on (KB Sync on covered; power-on against load not determinable in the harness)
- [ ] Kick pitch of A:29 layer A (36 Hz native, 42 Hz LLE) and the level of layer B have a named cause

## Out of Scope
Making `--synth-arp-step-law` the default.

## Summary of Changes
Time 0 is a grid point for Gate patterns (default, `--legacy-gate-pattern-start`) and, under the step law, for Arp / Poly patterns. [sequencer-first-position](../docs/research/sequencer-first-position.md). Open: A:29 kick pitch and layer B level.
