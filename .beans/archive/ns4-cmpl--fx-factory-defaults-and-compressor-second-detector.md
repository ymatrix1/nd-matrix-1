---
# ns4-cmpl
title: 'FX factory defaults and the compressor second detector'
status: completed
type: task
priority: normal
created_at: 2026-12-23T04:00:00Z
updated_at: 2026-12-23T05:00:00Z
parent: ns4-lle1
---

## Context
Mod 1 / Mod 2 rate in Hz, the EQ FREQ2 law and the compressor words were open ([fx-defaults](../../docs/research/fx-defaults.md)).

## Higher Goal
Make the native core match the firmware, with the LLE as oracle (epic `ns4-lle1`).

## Acceptance Criteria
- [x] Rates and words read from the firmware; FREQ2 resolved.
- [x] `--fx-compressor-limiter` with tests and an oracle null.

## Out of Scope
Moving a default. The master compressor row.

## Summary of Changes
D1266. Open: 384-program before / after and the owner's decision on the default.
