---
# ns4-udoc
title: 'Survey panel, menu and setting functions the manual does not describe'
status: in-progress
type: task
priority: normal
created_at: 2026-12-27T00:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
The owner asked for firmware behaviour the user manual does not describe.

## Higher Goal
Firmware parity.

## Acceptance Criteria
- [x] Menus and edit parameters compared with the manual, recorded in `docs/research/`
- [x] The Synth pan mode reproduced on the booted ARM with a committed check
- [ ] Messages outside the menu string clusters compared one by one
- [ ] Pan control and CC 40 / 41 / 36 in the engine (after PR 1836)

## Out of Scope
MIDI controllers (PR 1836), pedal menu types (PR 1844).

## Summary of Changes
`docs/research/undocumented-panel-functions.md`, `tools/arm_pan_mode.py`.

## Triage 2026-12-29

State at main `48c07c6b`: partial. Messages outside the menu clusters; no synth pan control.
