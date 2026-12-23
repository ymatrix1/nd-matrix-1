---
# ns4-arsl
title: 'Arpeggiator: the firmware step selector (Random, ZigZag, Poly, KB Sync)'
status: completed
type: task
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context
31 factory programs use the arpeggiator. Random, ZigZag, Poly, Gate and KB Sync were written from the manual (audit G22).

## Higher Goal
The native core walks arpeggios the way the firmware does.

## Acceptance Criteria
- [x] ARM selector recovered and checked against the ARM routine
- [x] Ported behind a default-off switch with tests
- [x] KB Sync and Gate captured
- [x] Spec, research doc and audit row updated

## Out of Scope
Default flips; the RANGE and accent laws; step numbering with a Pattern on; hardware comparison.

## Summary of Changes
`--synth-arp-step-law` (`synth/arp_step_law.rs`), `tools/arm_arp_select.py`, `docs/research/arp-step-law.md`. Gate needed no change.
