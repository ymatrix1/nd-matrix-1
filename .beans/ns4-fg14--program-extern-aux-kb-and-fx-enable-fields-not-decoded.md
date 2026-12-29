---
# ns4-fg14
title: 'Program Extern, Aux KB, FX enable, pedal tap and Layer Scene fields are not decoded'
status: todo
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
- [ ] Offsets verified
- [ ] Decoded and applied where the engine has the feature

## Out of Scope
Extern host parameters (ns4-ymci).

## Summary of Changes
None yet.

## Triage 2026-12-29

State at main `48c07c6b`: open PR #1974. Extern and Aux KB applied; Layer Scene, FX enable and pedal switches have no engine feature.
