---
# ns4-shpd
title: 'Shaped piano release from the ARM tables'
status: completed
type: task
priority: normal
created_at: 2026-12-24T00:00:00Z
updated_at: 2026-12-24T00:00:00Z
---

## Context

Electric pianos, Wurlitzers and Clavinet play the engine's 80 ms release; the ARM sends a second-order fall whose words were not traced.

## Higher Goal

Piano releases as the firmware plays them.

## Acceptance Criteria

- [x] Source of the two words found and checked on the ARM
- [x] Opt-in port with unit tests, tables from the OS update file
- [x] Default render bit-identical

## Out of Scope

Timed ramp, default flips, hardware recordings.

## Summary of Changes

D1457, `piano/shaped_release.rs`, `--firmware-piano-shaped-release`, `tools/arm_piano_shaped_release.py`, `docs/research/piano-shaped-release.md`.
