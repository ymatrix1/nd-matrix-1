---
# ns4-cx41
title: 'CHOR variation on 40 bit registers by default (D1913)'
status: completed
type: task
priority: normal
created_at: 2026-12-27T00:00:00Z
updated_at: 2026-12-27T00:00:00Z
---

## Context
The exact CHOR variation was opt-in for its cost, removed in `ns4-cx40`.

## Higher Goal
Firmware paths are the default once validated.

## Acceptance Criteria
- [x] Default on, with `--legacy-chorus-ext40`.
- [x] Decision file and guard numbers.

## Out of Scope
The f32 `fw_pe` ports of the other effects.

## Summary of Changes
See [D1913](../docs/decisions/D1913-chor-variation-on-40-bit-registers-by-default.md).
