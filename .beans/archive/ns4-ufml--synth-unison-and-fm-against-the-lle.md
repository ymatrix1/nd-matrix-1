---
# ns4-ufml
title: Synth Unison and FM oscillator census gaps against the LLE
status: completed
type: task
priority: normal
created_at: 2027-01-02T07:00:00Z
updated_at: 2027-01-02T09:00:00Z
parent: ns4-lle1
---

## Context
`synth.unison.sample`, `synth.unison.level` and `synth.osc.fm` in the feature gap census.

## Higher Goal
Port what the firmware does and the core does not; keep opt-in what does not match, with the reason.

## Acceptance Criteria
- [x] The programs that use the three features compared with the LLE
- [x] Opt-in ports compared with the LLE
- [x] D2026 checked; reason recorded for what stays opt-in

## Out of Scope
Envelope, LFO, SHAPE saw and WAVE (another session); default changes D2026 does not allow.

## Summary of Changes
[synth-unison-fm-lle](../../docs/research/synth-unison-fm-lle.md). No engine change: `--sample-unison-fw` stays opt-in (2 programs further, 3.5 dB of extra level, cause not found); the FM and analog Unison gaps have nothing new to port here.
