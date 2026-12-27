---
# ns4-rsv1
title: Read the Clavinet release tables at reserve, not on the first apply
status: completed
type: bug
priority: high
created_at: 2026-12-27T09:50:00Z
updated_at: 2026-12-27T09:50:00Z
---

## Context

D1862 made `apply_exact` load the shaped release tables on its first call, which reads `NS4_WAVE_TABLES`. The environment read allocates (on Windows also when the variable is unset), so `the_rotary_bus_processor_survives_layer_init_and_undo_without_allocating` fails on the Windows job of `main`.

## Higher Goal

Switching options on a reserved engine allocates nothing.

## Acceptance Criteria

- [x] `reserve_audio_stages` reads the tables
- [x] A unit test fails without it

## Out of Scope

Other environment reads of `apply_to`.

## Summary of Changes

`engine/program_fx.rs`; spec line in `piano-engine.md`.
