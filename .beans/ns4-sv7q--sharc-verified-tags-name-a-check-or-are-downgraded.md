---
# ns4-sv7q
title: 'nord-sharc: every VERIFIED tag names a check or is downgraded'
status: completed
type: task
priority: high
created_at: 2026-12-27T01:30:00Z
updated_at: 2026-12-27T01:30:00Z
---

## Context
`tools/check_verified.py` (bean `ns4-vg7k`) listed 234 `nord-sharc` tags in its baseline.

## Higher Goal
No VERIFIED tag without a check that compares it.

## Acceptance Criteria
- [x] No `crates/nord-sharc` line left in `tools/verified-baseline.txt`
- [x] No tag upgraded

## Out of Scope
Other crates.

## Summary of Changes
158 tags name an existing test, 7 have a new or extended test, 69 no longer claim VERIFIED. No wrong value found.
