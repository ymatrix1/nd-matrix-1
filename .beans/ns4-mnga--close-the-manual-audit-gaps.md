---
# ns4-mnga
title: 'Close the gaps of the manual v1.6X audit'
status: todo
type: epic
priority: high
created_at: 2026-12-27T03:30:00Z
updated_at: 2026-12-27T03:30:00Z
---

## Context
[manual-audit-2026-12-27](../docs/research/manual-audit-2026-12-27.md): 1,346 behaviours; 486 tested, 109 untested, 589 partial, 129 missing, 33 hardware only. A second reading found 8 overstated `tested` rows without auditing all of them. The row list and its CI check are PR 1834.

## Higher Goal
Every behaviour in the manual works and has a test.

## Acceptance Criteria
- [ ] PR 1830 (Store whole program) and PR 1834 (matrix and CI check) merged
- [ ] Missing rows: one child bean per chapter, then closed
- [ ] Partial rows: the same
- [ ] Untested rows get a test
- [ ] `tested` rows confirmed to cover their behaviour

## Out of Scope
Rows that need the physical instrument.

## Summary of Changes
