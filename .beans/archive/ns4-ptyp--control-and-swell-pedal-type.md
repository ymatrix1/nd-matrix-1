---
# ns4-ptyp
title: 'Pedal menu: Control and Swell Pedal Type (manual p.60)'
status: completed
type: task
priority: normal
created_at: 2026-12-27T00:00:00Z
updated_at: 2026-12-27T00:00:00Z
---

## Context
Audit: the Control and Swell Pedal Type settings were shown and had no effect.

## Higher Goal
Each setting does what it does on the instrument.

## Acceptance Criteria
- [x] Firmware handlers and conversion law found and checked (`tools/arm_analog_laws.py check`)
- [x] Control Pedal Type reaches the engine; default unchanged
- [x] Swell Pedal Type shown to have no value effect, recorded
- [x] Tests, spec and research note

## Out of Scope
GAIN law (ns4-pgan). Rotor Pedal Type and Foot Switch Type. Jack detection codes.

## Summary of Changes
`engine/pedal_jack.rs`, host parameter `pedx_ctrl_type`, standalone menu edit, `panel-analog-inputs.md` s8. Only Nord SP-2 has its own curve.
