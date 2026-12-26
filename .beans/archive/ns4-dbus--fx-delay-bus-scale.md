---
# ns4-dbus
title: Settle the absolute scale at the FX delay bus input
status: completed
type: task
created_at: 2026-12-24T00:00:00Z
updated_at: 2026-12-24T00:00:00Z
---

## Context
docs/research/fx-delay-bus-and-colour.md left the engine sample against the FX bus at the delay input open (PR 1411).

## Higher Goal
The native delay's level dependent parts (level stage, Analog shaper, packed line) see the signal the firmware's see.

## Acceptance Criteria
- [x] The words in front of and behind each delay unit identified in the LLE (`tools/lle_fx_delay_scale.py`)
- [x] Opt-in port `--fx-delay-bus-scale`; default render unchanged
- [x] Unit tests, research note, spec, decision

## Out of Scope
Default flips, native voice levels, Program Level placement, hardware recordings.

## Summary of Changes
`fx/fw_delay_bus.rs`, `FirmwareFx::delay_bus_scale`, the organ fader and piano bus word handed to the racks per block, `tools/lle_fx_delay_scale.py`, the research note and spec.
