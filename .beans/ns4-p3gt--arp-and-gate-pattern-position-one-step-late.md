---
# ns4-p3gt
title: 'Arp and gate pattern position is one step late against the LLE (issue 940)'
status: todo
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
- [ ] A test that fails without the change
- [ ] Pattern (step law) and Gate mode take position 0 at the first grid point
- [ ] Check power-on against program load, and KB Sync on
- [ ] Kick pitch of A:29 layer A (36 Hz native, 42 Hz LLE) and the level of layer B have a named cause

## Out of Scope
Making `--synth-arp-step-law` the default.

## Summary of Changes
None yet.
