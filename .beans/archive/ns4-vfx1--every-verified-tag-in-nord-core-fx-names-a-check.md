---
# ns4-vfx1
title: Every VERIFIED tag in nord-core fx names a check
status: completed
type: task
priority: normal
created_at: 2026-12-26T00:00:00Z
updated_at: 2026-12-26T00:00:00Z
---

## Context

`tools/check_verified.py` listed VERIFIED tags under `crates/nord-core/src/fx` that named no existing check.

## Higher Goal

Every VERIFIED tag is true and testable.

## Acceptance Criteria

- [x] No `crates/nord-core/src/fx` line left in `tools/verified-baseline.txt`
- [x] Each tag names a check that runs, or is retagged EMPIRICAL

## Out of Scope

Other crates and modules.

## Summary of Changes

`Check:` lines on the tags (generators updated), three new tests, seven tags retagged EMPIRICAL (RECIPS seed wording included).
