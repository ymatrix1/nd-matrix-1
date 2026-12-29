---
# ns4-drvc
title: 'Check the Filter Drive curves against every word of the image tables'
status: completed
type: task
priority: normal
created_at: 2026-12-28T00:00:00Z
updated_at: 2026-12-28T00:00:00Z
---

## Context
The fitted Drive curves (default on) were EMPIRICAL: the fit error was measured once and the test checked a few sampled words.

## Higher Goal
Every default behaviour is backed by the firmware or says why not.

## Acceptance Criteria
- [x] A test compares both curves with all 1025 words of their tables in the PNO core 2 image
- [x] The test fails when a coefficient changes

## Out of Scope
The filter order around the stage and the chip-unit input level, still EMPIRICAL. The spec (`synth-engine.md` is edited by open pull requests).

## Summary of Changes
One image-gated test and two tags in `fw_voice_drive.rs`, one sentence in `synth-filter-drive.md`.
