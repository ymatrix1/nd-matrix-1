---
# ns4-fg14
title: 'Program Extern, Aux KB, FX enable, pedal tap and Layer Scene fields are not decoded'
status: completed
type: task
priority: low
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
[Note](../docs/research/file-feature-gaps.md): no factory program uses them (constant or off). User programs can.

## Higher Goal
User programs keep these settings.

## Acceptance Criteria
- [x] Offsets verified
- [x] Decoded and applied where the engine has the feature

## Out of Scope
Extern host parameters (ns4-ymci).

## Summary of Changes
Extern (three layers, CC values with morph), Layer Scene, Aux KB, FX enable and pedal switches are decoded; Extern and the Aux KB switch and curve are applied and shown. Evidence: `tools/arm_program_fields.py`, 73 of 73 ([program-recall-fields](../../docs/research/program-recall-fields.md)); Aux KB curve and the two pedal switches are EMPIRICAL. Not applied: Layer Scene, FX enable, pedal switches. Store is `ns4-stop`.

## Triage 2026-12-29

State at main `48c07c6b`: open PR #1974. Extern and Aux KB applied; Layer Scene, FX enable and pedal switches have no engine feature.
