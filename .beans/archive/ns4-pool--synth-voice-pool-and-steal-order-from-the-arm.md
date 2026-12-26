---
# ns4-pool
title: Synth voice pool and steal order as the ARM does
status: completed
type: task
created_at: 2026-12-23T20:40:00Z
updated_at: 2026-12-23T21:00:00Z
parent: ns4-lle1
---

## Context

The engine gives each synth layer 16 voices and cuts the quietest one (audit G21, untagged).

## Higher Goal

The synth voice logic follows the firmware.

## Acceptance Criteria

- [x] Pool size, layer sharing and steal order traced on the ARM harness.
- [x] Ported behind a default-off switch with tests; default renders unchanged.

## Out of Scope

A default flip, the DSP's fade of a cut voice.

## Summary of Changes

`--synth-fw-voice-pool`, `synth/voice_pool.rs`, `engine/voice_pool.rs`, `tools/arm_voice_pool.py`, research note and decision record.
