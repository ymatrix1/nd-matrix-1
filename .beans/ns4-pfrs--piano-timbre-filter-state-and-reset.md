---
# ns4-pfrs
title: 'Piano filters: check plugin reset and headless self-test coverage'
status: todo
type: task
priority: low
created_at: 2026-12-30T15:30:00Z
updated_at: 2026-12-30T15:30:00Z
---

## Context
Left over from PR #1259 (opt-in piano filters): the headless self-test and the plugin reset may not cover the filters. Not verified. The stale filter state while off is already fixed (`timbre_filter.idle()`, test `a_pass_through_off_drops_the_old_filter_state`).

Found by a review of the cloud sessions before archiving them, at main `ed0aecf6f`.

## Higher Goal
Reset and self-test cover the piano filters.

## Acceptance Criteria
- [ ] Verified against current main
- [ ] Fixed with tests, or dropped with a reason

## Out of Scope
Anything not named above.

## Summary of Changes
None yet.
