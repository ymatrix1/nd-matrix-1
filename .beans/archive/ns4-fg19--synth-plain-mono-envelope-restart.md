---
# ns4-fg19
title: 'Synth plain Mono: envelope restart on an overlapping key is not settled'
status: completed
type: task
priority: low
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-28T12:00:00Z
---

## Context
[Census](../docs/research/feature-gap-census.md): 34 programs.

## Higher Goal
Mono playing restarts envelopes as the firmware does.

## Acceptance Criteria
- [x] Firmware behaviour recorded and matched by a test

## Out of Scope
Legato.

## Summary of Changes
Full-machine run: plain Mono restarts the envelopes from their level on an overlapping key and on the return to a held key; Legato does not; both restart from the current level on a key struck during the release. Native does the same by default (`synth/mono_restart.rs`, `--legacy-synth-mono-restart`). Sample layers are not covered.
