---
# ns4-gp24
title: 'Chain census rerun on current main and per-feature gap ranking (audio-remaining row 24)'
status: completed
type: task
priority: normal
created_at: 2026-12-23T02:40:00Z
updated_at: 2026-12-23T09:35:00Z
---

## Context
audio-remaining row 24. The last chain census ran on 2026-12-07, and `program_sweep.py` still classified paths as of 2026-11-21.

## Higher Goal
Know which assumed or unmodelled features affect the most factory programs.

## Acceptance Criteria
- [x] Per-feature ranking by programs affected (`tools/program_gaps.py`, `docs/research/feature-gap-census.md`)
- [x] Tool bugs found are fixed with tests (SY tap read layer A only; reverb model, layer B percussion and EQ counts in `program_sweep.py`; stale status table)
- [x] Chain tap census of the 384 programs rerun and `chain-tap-census.md` refreshed
- [x] audio-remaining row 24 updated

## Out of Scope
Engine or default audio changes.

## Summary of Changes
- Ranking: `tools/program_gaps.py` and rule modules, `docs/research/feature-gap-census.md`, `data/feature-gaps.json`.
- Coverage: `program-coverage.md` and `data/program-sweep.json` regenerated with path-use totals.
- Chain census: 384 of 384 records; `chain-tap-census.md`, its CSV and audio-remaining row 24 refreshed.
- Tool fixes with tests: SY tap summed over the three voice slots; reverb model, layer B percussion and EQ counts.
