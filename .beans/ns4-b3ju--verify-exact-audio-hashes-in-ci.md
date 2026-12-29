---
# ns4-b3ju
title: 'CI verifies the exact audio hashes of golden_render'
status: todo
type: task
priority: normal
created_at: 2026-12-29T04:00:00Z
updated_at: 2026-12-29T04:00:00Z
---

## Context
`crates/nord-core/tests/golden_render.rs` compares SHA-256 values only when `NS4_GOLDEN_EXACT` is set, and CI never sets it. On Linux x86_64 at `abb9d22e` they pass in debug and release ([test-coverage-2026-12-29](../docs/research/test-coverage-2026-12-29.md)).

## Higher Goal
A change to the default sound is seen in the PR that makes it.

## Acceptance Criteria
- [ ] The Linux CI job sets `NS4_GOLDEN_EXACT=1` for that test.
- [ ] The module comment about debug builds is checked and corrected.
- [ ] A changed hash is updated only with a stated reason.

## Out of Scope
Exact hashes on Windows and macOS.

## Summary of Changes
