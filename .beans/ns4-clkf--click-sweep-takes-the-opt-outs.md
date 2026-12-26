---
# ns4-clkf
title: 'click_sweep takes the opt-outs and the OS tables'
status: completed
type: task
priority: normal
created_at: 2026-12-26T06:00:00Z
updated_at: 2026-12-26T06:00:00Z
parent: ns4-4qrk
---

## Context
`click_sweep` started from `FirmwareOptions::default()`: it ignored every `--legacy-*` opt-out and never loaded the tables of `NS4_WAVE_TABLES`, unlike `program_sweep`.

## Higher Goal
A flipped default can be checked for clicks against its opt-out.

## Acceptance Criteria
- [x] Options parsed like `program_sweep`'s default mode
- [x] Test for an opt-out

## Out of Scope
Click thresholds and causes.

## Summary of Changes
`crates/nord-tools/src/bin/click_sweep.rs`, spec `click-detector.md`.
