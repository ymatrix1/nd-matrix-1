---
# ns4-alk1
title: 'ARM routine behind the late first arpeggio key'
status: completed
type: task
priority: normal
created_at: 2026-12-26T22:00:00Z
updated_at: 2026-12-26T23:30:00Z
---

## Context
The owner asked whether the firmware really plays a grid step a first key just missed (pull request 1568, seen in the LLE only).

## Higher Goal
The native core matches the firmware.

## Acceptance Criteria
- [x] ARM routine, window and unit found on v1.66 and v1.68
- [x] Modes measured: Down, Up/Down, Random, Poly, Gate, Pattern

## Out of Scope
Changing pull request 1568 or the engine.

## Summary of Changes
`docs/research/arp-late-key.md`, `tools/arm_arp_late_key.py`.
