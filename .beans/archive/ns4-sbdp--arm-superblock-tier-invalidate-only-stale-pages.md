---
# ns4-sbdp
title: 'ARM superblock tier: invalidate only stale pages, no flush per probe and IRQ'
status: completed
type: task
created_at: 2026-12-24T03:30:00Z
updated_at: 2026-12-24T03:30:00Z
---

## Context
The `sb` tier of the offline LLE was slower than the baseline: `arm_tier` flushed every trace after each idle probe and timer interrupt.

## Higher Goal
A faster offline oracle.

## Acceptance Criteria
- [x] Only traces that read a stale page are revalidated
- [x] Digest identical to the baseline
- [x] Measured before and after (docs/specs/arm0-superblocks.md s6)

## Out of Scope
The rest of W4-SEAM; tiering the idle probes and the timer handler.

## Summary of Changes
`Machine::sb` placeholder mailbox, `drain_stale` absorbs it, `arm_tier` no longer flushes per probe and IRQ.
