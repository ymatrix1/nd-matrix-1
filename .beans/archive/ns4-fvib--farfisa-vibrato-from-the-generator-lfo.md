---
# ns4-fvib
title: 'Farfisa vibrato: the generator LFO with the ARM words, opt-in'
status: completed
type: task
priority: normal
created_at: 2026-12-24T00:00:00Z
updated_at: 2026-12-24T00:00:00Z
---

## Context
The Farfisa vibrato ran our scanner model (ASSUMED); the order of its four types and their depth words were open.

## Higher Goal
The opt-in Farfisa divider vibrates as the firmware's generator does.

## Acceptance Criteria
- [x] Rate and depth word of each type verified on the ARM
- [x] LFO ported behind `--farfisa-vibrato on`, program type read on load
- [x] Pipe: the extra scanner can be dropped (`--pipe-vibrato on`)
- [x] Default audio unchanged

## Out of Scope
Type names, hardware recording, default change, Vox LFO.

## Summary of Changes
`organ/farfisa_lfo.rs`, the flag, `tools/arm_farfisa_vibrato.py`, research `organ-farfisa-vibrato.md`.
