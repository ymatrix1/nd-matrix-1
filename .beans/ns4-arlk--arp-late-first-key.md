---
# ns4-arlk
title: 'Arpeggiator: start time of the first step, late key window'
status: completed
type: task
priority: normal
created_at: 2026-12-25T12:30:00Z
updated_at: 2026-12-25T12:30:00Z
---

## Context
`synth-census-1224-causes.md` section 3 left open whether the arpeggio gaps against the LLE are start phase.

## Higher Goal
The native core does what the firmware does.

## Acceptance Criteria
- [x] Start time measured on the LLE and natively, KB Sync off and on, Master Clock off and on
- [x] Late first key window measured and ported under `--synth-arp-step-law`, default unchanged
- [x] 18 factory programs compared, default, step law and `SW`

## Out of Scope
Default flip; the late key window in Poly, Gate and with a Pattern.

## Summary of Changes
`late_key_plays_missed_step` in `synth/arp_step_law.rs`, tests, spec, `docs/research/arp-start-phase.md`.
