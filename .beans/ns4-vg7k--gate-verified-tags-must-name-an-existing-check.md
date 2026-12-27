---
# ns4-vg7k
title: 'Gate: every VERIFIED tag names a check that exists'
status: completed
type: task
priority: high
created_at: 2026-12-26T20:17:41Z
updated_at: 2026-12-26T20:17:41Z
---

## Context
[verified-tag-audit](../docs/research/verified-tag-audit.md): nothing stops a VERIFIED tag with no check.

## Higher Goal
A VERIFIED tag is never false.

## Acceptance Criteria
- [x] `tools/check_verified.py` with unit tests, run in CI.
- [x] Existing violations in a baseline that may only shrink.
- [x] The audit note says what the gate proves and what it does not.

## Out of Scope
Tag text and values; whether a named check is meaningful; image-gated skips.

## Summary of Changes
`tools/check_verified.py`, `tools/verified-baseline.txt`, one CI step, doc updates.
