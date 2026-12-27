---
# ns4-m4cb
title: 'alloc_workers test fails on macOS: the Barrier allocates inside the counted window'
status: completed
type: bug
priority: high
created_at: 2026-12-26T20:30:00Z
updated_at: 2026-12-26T20:30:00Z
---

## Context
`an_allocation_on_an_fx_worker_is_counted` (f9bf1251, PR #1660) fails on every macOS run of CI on `main` with 4 allocator calls instead of 2.

## Higher Goal
`main` green on macOS, which `docs/RELEASING.md` requires before a tag.

## Acceptance Criteria
- [x] The test window holds only the `Box` and its free.

## Out of Scope
The counting allocator and `FxPool`.

## Summary of Changes
The two tasks meet on an atomic spin instead of `std::sync::Barrier`, whose pthread mutex and condvar are boxed on first use on Apple targets.
