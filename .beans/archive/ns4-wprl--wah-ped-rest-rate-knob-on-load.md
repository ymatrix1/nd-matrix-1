---
# ns4-wprl
title: 'FX: a PED wah loads at the Rate knob, as the ARM sends it (opt-in)'
status: completed
type: task
priority: low
created_at: 2026-12-26T00:00:00Z
updated_at: 2026-12-26T00:00:00Z
---

## Context
OQ54 was marked as needing hardware. The ARM run shows CC 11 drives the Wah PED, CC 4 does not, and a type select or rate edit sends the Rate knob again.

## Higher Goal
Answer "needs hardware" items from the firmware.

## Acceptance Criteria
- [x] Committed ARM check (`tools/arm_wah_ped.py`)
- [x] `--fx-wah-ped-rest` puts a loaded PED wah at the Rate knob also after the pedal moved

## Out of Scope
Making the switch a default: a program load was not run on the ARM.

## Summary of Changes
`engine/pedals.rs` separates the load position from a pedal movement; test and research updated.
