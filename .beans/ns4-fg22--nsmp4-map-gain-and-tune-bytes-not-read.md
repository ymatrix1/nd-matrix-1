---
# ns4-fg22
title: 'Sample map: per-key value and section gains of `.nsmp4` are not read'
status: todo
type: task
priority: high
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
[Note](../docs/research/file-feature-gaps.md): a 24-bit per-key value that looks like a gain (83 sounds, 49 programs; ASSUMED), a signed triple (4 sounds) and other map values (up to 67 sounds) are ignored.

## Higher Goal
Sample sounds have the level balance the file stores.

## Acceptance Criteria
- [ ] Meaning confirmed on the ARM
- [ ] Read and applied, or recorded as unused

## Out of Scope
Sty velocity fields, peaking EQ (ns4-sq7e).

## Summary of Changes
None yet.

## Triage 2026-12-29

State at main `48c07c6b`: not started. Per key value and section gains not traced on the ARM.
