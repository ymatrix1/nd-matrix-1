---
# ns4-clv7
title: 'Piano release tail and String Res: what the ARM and the LLE settle'
status: completed
type: task
priority: normal
created_at: 2026-12-27T04:30:00Z
updated_at: 2026-12-27T06:00:00Z
---

## Context

45 of 79 piano only programs over 10 dB after the note off, and String Res on assumed resonators (223 programs).

## Higher Goal

Port what the firmware settles.

## Acceptance Criteria

- [x] Separate the key-up level (issue 1721) from the rest of the tail
- [x] Make the validated release default (Clavinet), with opt-out and sweep
- [x] Test the resonance voices against the LLE (not validated; findings recorded)

## Out of Scope

The key-up sample level (issue 1721, pull request 1847).

## Summary of Changes

`firmware_clav_release` default; [piano-shaped-release](../../docs/research/piano-shaped-release.md), [piano-resonance-voices](../../docs/research/piano-resonance-voices.md) s7.
