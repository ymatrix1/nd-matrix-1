---
# ns4-o9gq
title: Organ dry colour by model against the LLE
status: completed
type: task
priority: normal
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context
A partial native against LLE ranking showed the organ dry colour at a median of 6 dB, 7 of 8 programs out.

## Higher Goal
The native core matches the firmware, with the LLE as oracle.

## Acceptance Criteria
- [x] Every factory program with a sounding organ measured on current `main`, split by model.
- [x] What explains a difference is ported as an opt-in path and verified against the LLE, with no constant fitted to clips.
- [x] What is left is recorded with its evidence.

## Out of Scope
Changing a default; the Leslie and vibrato gaps; the octave limit per keyboard zone (OQ95).

## Summary of Changes
The LLE firmware routing now copies both organ passes (D1316a). `--pipe2-wave on`; the B3 stage windows widened to 80 words and `b3-fw-keys.csv` rebuilt; `lle_census_native --organ-only`; `docs/research/organ-dry-gap-by-model.md`.
