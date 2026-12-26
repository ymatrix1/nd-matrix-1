---
# ns4-w25b
title: TD-38, plugin allocation tests count the FX workers
status: completed
type: task
priority: normal
created_at: 2026-12-26T00:00:00Z
updated_at: 2026-12-26T00:00:00Z
---

## Context
The counting allocators were armed per thread.

## Higher Goal
No uncounted allocation on an audio-path thread.

## Acceptance Criteria
- [x] Workers are counted
- [x] A test shows a worker allocation is counted

## Out of Scope
The standalone GUI allocation tests.

## Summary of Changes
tests/support/alloc_count.rs shared by the plugin tests; fx_pool::is_fx_worker.
