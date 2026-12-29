---
# ns4-fg19
title: 'Synth plain Mono: envelope restart on an overlapping key is not settled'
status: todo
type: task
priority: low
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
[Census](../docs/research/feature-gap-census.md): 34 programs.

## Higher Goal
Mono playing restarts envelopes as the firmware does.

## Acceptance Criteria
- [ ] Firmware behaviour recorded and matched by a test

## Out of Scope
Legato.

## Summary of Changes
None yet.

## Triage 2026-12-29

State at main `48c07c6b`: open PR #1982. Mono restart from the envelope level, default.
