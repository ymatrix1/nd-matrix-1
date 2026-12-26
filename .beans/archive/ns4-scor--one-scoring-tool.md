---
# ns4-scor
title: 'One scoring tool for hardware pairs, factory census, sweep and clips'
status: completed
type: task
priority: normal
created_at: 2026-12-26T00:00:00Z
updated_at: 2026-12-26T00:00:00Z
---

## Context

Scoring is spread over census, sweep and clip scripts, and a census rerun renders the LLE again.

## Higher Goal

One command, one metric set, hardware first, fast to rerun after a default flip.

## Acceptance Criteria

- [x] Hardware pairs from a local directory, anonymous in the output
- [x] Factory census with a content-keyed LLE cache
- [x] Program sweep health and the 17 clips as an alarm
- [x] `--shard K/N` and a merge that recomputes scores
- [x] Tests and `docs/research/score-tool.md`

## Out of Scope

Editing the census session's tools. Changing any default.

## Summary of Changes

`tools/score.py` with `tools/score_*.py`; method and timings in `docs/research/score-tool.md`.
