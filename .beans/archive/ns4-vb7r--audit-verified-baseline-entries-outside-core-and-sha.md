---
# ns4-vb7r
title: 'Audit VERIFIED baseline entries outside nord-core and nord-sharc'
status: completed
type: task
priority: high
created_at: 2026-12-26T23:20:00Z
updated_at: 2026-12-26T23:20:00Z
---

## Context
`tools/verified-baseline.txt` (PR 1729) lists VERIFIED tags that name no existing check.

## Higher Goal
Every VERIFIED tag is true and testable.

## Acceptance Criteria
- [x] Every baseline entry outside `crates/nord-core` and `crates/nord-sharc` names a run check, or is retagged.
- [x] Wrong values have their own draft fix PR with a regression test.
- [x] Those lines are removed from the baseline.

## Out of Scope
`crates/nord-core`, `crates/nord-sharc`.

## Summary of Changes
184 lines resolved: 71 existing checks, 72 new or strengthened tests, 38 retagged, 3 reworded, 0 wrong values. See `docs/research/verified-tag-audit.md` section 7.
