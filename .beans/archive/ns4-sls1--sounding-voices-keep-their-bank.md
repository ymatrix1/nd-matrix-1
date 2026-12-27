---
# ns4-sls1
title: 'A program change cuts sounding piano and sample voices'
status: completed
type: bug
priority: high
created_at: 2026-12-27T02:10:00Z
updated_at: 2026-12-27T03:30:00Z
---

## Context
Manual audit gap: `replace_sound` / `replace_sample` stopped every voice (manual p.7: sustaining notes are maintained).

## Higher Goal
The native core matches the firmware.

## Acceptance Criteria
- [x] The firmware rule read on the booted ARM
- [x] Sounding voices keep their bank, with tests that fail without the change

## Out of Scope
Old voices and effect tails keeping their old parameters.

## Summary of Changes
`piano.rs`, `synth/`, `tools/arm_program_switch.py`, research and specs.
