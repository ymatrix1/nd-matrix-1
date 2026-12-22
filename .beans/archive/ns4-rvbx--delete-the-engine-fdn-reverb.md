---
# ns4-rvbx
title: Delete the engine FDN reverb
status: completed
type: task
priority: normal
created_at: 2026-12-22T00:00:00Z
updated_at: 2026-12-22T00:00:00Z
---

## Context

The firmware reverb is the default since D410. The engine FDN was a second implementation behind legacy flags.

## Higher Goal

One reverb implementation, the one that matches the firmware.

## Acceptance Criteria

- [x] FDN and the reverb FX switches deleted
- [x] `--legacy-reverb` / `--engine-reverb` refused
- [x] Default render unchanged (`render_hash`)

## Out of Scope

Mod 1 / Mod 2 engine models; firmware reverb routines.

## Summary of Changes

See D1094 (PR 1094).
