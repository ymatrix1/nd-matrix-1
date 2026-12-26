---
# ns4-rvfu
title: Review follow-ups of 1480, 1483 and 1488
status: completed
type: task
priority: normal
created_at: 2026-12-24T18:30:00Z
updated_at: 2026-12-24T18:30:00Z
---

## Context
Non-blocking review notes on merged PRs, each confirmed on `main`.

## Higher Goal
The tests and docs hold what the merged changes claim.

## Acceptance Criteria
- [x] 1483: a test tells the log distance of `PcmFeed` from a linear one
- [x] 1483: the files of the octave image test have instructions
- [x] 1488: the `done_{tag}` clause of `job_done` is covered
- [x] 1488: a failed rerun of the SMP, program and SY layer censuses leaves no done marker
- [x] 1480: the `STAGES` tag of `fx_pump_self_start.rs` cites the right notes

## Out of Scope
Splitting `fw_route/tests.rs` (1474): PR 1520 edits that file. `lle_parity_census.py`, `nord-arm`, any sound change.

## Summary of Changes
Tests, doc comments and `docs/research/sample-pitch-census.md` s10. The three censuses drop a job's marker before they replace its files (`unmark_job`). With OS v1.66 and the factory backup, the documented commands build the image files and the octave test passes.
