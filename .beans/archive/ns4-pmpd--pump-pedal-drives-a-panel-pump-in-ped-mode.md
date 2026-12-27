---
# ns4-pmpd
title: Pump pedal reaches a PED Pump by default
status: completed
type: feature
priority: normal
created_at: 2026-12-27T00:00:00Z
updated_at: 2026-12-27T00:00:00Z
---

## Context

Triple Pedal audit: a Mod 1 set to Pump with PED on the panel never received the pedal; only a
loaded program's Pump PED did, under `--fx-pump-ped`.

## Higher Goal

The pedal functions of the manual work from the panel.

## Acceptance Criteria

- [x] CC 87 checked on the ARM (`tools/arm_pump_ped.py`)
- [x] A press restarts a loaded PED Pump's firmware routine and ducks a panel one
- [x] On by default with `--legacy-pump-pedal`; renders without a press unchanged
- [x] Tests, spec, research note, decision D1792

## Out of Scope

The pedal jacks (no pedal board in the harness).

## Summary of Changes

Restart counter in the firmware PUMP stage, panel units through the engine model, default on.
