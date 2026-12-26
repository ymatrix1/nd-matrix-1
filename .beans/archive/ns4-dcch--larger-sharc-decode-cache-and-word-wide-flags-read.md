---
# ns4-dcch
title: 'Faster SHARC interpreter: larger decode cache, word-wide FLAGS read'
status: completed
type: task
priority: normal
created_at: 2026-12-24T02:45:00Z
updated_at: 2026-12-24T03:10:00Z
parent: ns4-lle1
---

## Context
On the LLE interpreter the 4096-slot decode cache missed on the DSP images, and `flags_value` looped over
16 flags.

## Higher Goal
A faster offline LLE oracle with identical output.

## Acceptance Criteria
- [x] Cache sizes measured, same digest
- [x] `flags_value` without a loop, checked against the per-flag definition

## Out of Scope
The uop tier (`ns4-orsp`), threading, the ARM tiers.

## Summary of Changes
`DECODE_CACHE_SIZE` 32768, word-wide `flags_value`. EMPIRICAL: median DSP time of 7 runs 11.63 s to 8.59 s.
