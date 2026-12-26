---
# ns4-a12r
title: 'Audio backlog refresh: fix statements that disagree with the code'
status: completed
type: task
priority: normal
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context
An audio backlog refresh on 2026-12-23 found statements in docs and comments that disagree with `main`.

## Higher Goal
Docs, comments and tool output say what the code does.

## Acceptance Criteria
- [x] `lle-engine.md`: which cores make audio, and when FX2 does
- [x] Multi-tap reverb comments: type 6 is covered (D297)
- [x] One `OQ34`; the `DM(0x3E021)` row is `OQ93`
- [x] `control-inventory.md`: `piano.select_dial` is `UiOnly`
- [x] Synth audit G19 and G31 match the defaults
- [x] `OQ90` is in the answered list (closed by #1254 while this work was open)

## Out of Scope
Default flips, LLE re-measurement (no local images), recounting the audit population (no bank).

## Summary of Changes
Docs and comments; two gap titles in `synth_usage/gaps.rs` with a test; the reverb words generator header with a test that the committed file is its output.
