---
# ns4-vsyn
title: Synth VERIFIED tags name a check that compares them
status: completed
type: task
priority: high
created_at: 2026-12-27T01:00:00Z
updated_at: 2026-12-27T01:00:00Z
---

## Context
`tools/verified-baseline.txt` (#1729) listed 180 synth VERIFIED tags naming no check.

## Higher Goal
Every VERIFIED tag is true and testable.

## Acceptance Criteria
- [x] Each entry has a named check, or is downgraded, or is reported wrong or left with the reason.
- [ ] Zero synth lines in the baseline (9 wait for #1764, #1753, #1769 and #1689).

## Out of Scope
Behaviour changes; other directories.

## Summary of Changes
Tags name existing or new tests; unsupported claims retagged EMPIRICAL; 171 baseline lines removed.
