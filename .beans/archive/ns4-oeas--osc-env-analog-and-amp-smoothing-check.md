---
# ns4-oeas
title: 'Synth: Osc Env Amount on analog waves and amp envelope smoothing'
status: completed
type: task
priority: normal
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context
Two synth items were listed as not ported (audio-remaining row 22, ROADMAP 7b).

## Higher Goal
The native synth matches the firmware.

## Acceptance Criteria
- [x] Checked `main` and the open PRs before porting.
- [x] Osc Env Amount on analog waves: evidence that `--synth-fw-osc-ctrl` covers it, with the factory count.
- [x] Amp envelope smoothing: measured in the oracle and documented.

## Out of Scope
Sample branch of `synth/render.rs`, Filter Drive, default flips.

## Summary of Changes
Research note and data; stale lines in ROADMAP, audio-remaining and morph-census corrected. No engine change: nothing left to port for item 1, nothing portable found for item 2 (the ROADMAP item stays open).
