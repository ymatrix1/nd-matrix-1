---
# ns4-frlv
title: 'Farfisa level: one opt-in flag reaches the LLE level'
status: completed
type: task
priority: normal
created_at: 2026-12-30T12:00:00Z
updated_at: 2026-12-30T12:00:00Z
---

## Context
The native Farfisa model is 5 to 7 dB above the LLE on two factory programs.

## Higher Goal
Organ parity (Farfisa).

## Acceptance Criteria
- [x] Source of the excess measured against the LLE with a committed tool
- [x] `--farfisa-processor on` alone selects the divider and the LFO, with tests
- [x] Level, colour and block time measured

## Out of Scope
Default change (ASSUMED parts, owner decision), release tail, width.

## Summary of Changes
`organ/tonewheel.rs`, `render_opts.rs`, `tools/lle_optin_levels.py`, [farfisa-level](../docs/research/farfisa-level.md).
