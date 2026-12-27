---
# ns4-prv0
title: 'Narrow provenance wording found by the post-merge review'
status: completed
type: task
priority: normal
created_at: 2026-12-27T07:00:00Z
updated_at: 2026-12-27T07:00:00Z
---

## Context
A post-merge review of #1782, #1785, #1796 and #1801 found comments and spec lines that claim more than their check proves, or are garbled.

## Higher Goal
Provenance tags can be trusted (`.agents/rules/provenance-in-code.md`).

## Acceptance Criteria
- [x] The Touch recall claim reads 12 recalls VERIFIED and 384 programs EMPIRICAL in `piano.rs` and `piano-engine.md`
- [x] The held-back `piano-engine.md` wording of #1782 is applied
- [x] `COMP_BLOCK` has a test that fails when its value is wrong
- [x] The `STATE_IDLE` tag names what the test really sends
- [x] The garbled `KEYS` comment is fixed

## Out of Scope
Any behaviour change; new ARM or oracle runs.

## Summary of Changes
Comment, spec and test changes only.
