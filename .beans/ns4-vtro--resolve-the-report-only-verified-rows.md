---
# ns4-vtro
title: 'Resolve the report-only VERIFIED rows of fx and core'
status: completed
type: task
priority: normal
created_at: 2026-12-27T13:30:00Z
updated_at: 2026-12-27T13:30:00Z
---

## Context
The second VERIFIED pass left report-only rows that still said VERIFIED (`docs/research/data/verified-recheck-{fx,core}.csv`).

## Higher Goal
Every VERIFIED tag names a check that fails when the value changes and compares with firmware, LLE or a capture.

## Acceptance Criteria
- [x] Every row was looked up on current `main`
- [x] The remaining unchecked claims are retagged or name a real test
- [x] Specs mirror the retags

## Out of Scope
`crates/nord-core/src/{synth,organ,piano}/`; new ARM or oracle runs; any behaviour change.

## Summary of Changes
Comments, specs and the follow-up table in `docs/research/verified-tag-recheck.md`.
