---
# ns4-lfor
title: Synth LFO phase restarts on a program load as the ARM does
status: completed
type: task
created_at: 2026-12-24T01:20:00Z
updated_at: 2026-12-24T01:40:00Z
parent: ns4-lle1
---

## Context

Audit G34 left open whether a key or a program load resets the LFO phase.

## Higher Goal

The synth voice logic follows the firmware.

## Acceptance Criteria

- [x] Keys and program changes traced on the ARM harness.
- [x] Ported under `--synth-fw-lfo-gen` with tests; default renders unchanged.

## Out of Scope

A default flip, the second LFO lane for release tails.

## Summary of Changes

`synth/fw_lfo.rs::restart_lfo_on_load`, `engine/program.rs`, `tools/arm_lfo_reset.py`, research note, spec and decision record.
