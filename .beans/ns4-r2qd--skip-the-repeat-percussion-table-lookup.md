---
# ns4-r2qd
title: Skip the repeat B3 percussion table lookup
status: completed
type: bug
priority: low
created_at: 2026-12-22T00:00:00Z
updated_at: 2026-12-22T00:00:00Z
---

## Context
With `--b3-percussion-weights on`, each re-apply of the options looked the table up again (environment read, cache lock). Raised in the review of PR 1175.

## Higher Goal
Real-time safe option re-apply.

## Acceptance Criteria
- [x] A layer that holds the table is not loaded again; test fails without the change.

## Out of Scope
The same pattern in the key taper and wheel law setters.

## Summary of Changes
Early return in `set_b3_percussion_weights`.
