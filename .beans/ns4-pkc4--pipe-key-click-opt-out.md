---
# ns4-pkc4
title: 'Pipe layers: switch off the synthetic key click'
status: completed
type: task
priority: normal
created_at: 2026-12-29T20:00:00Z
updated_at: 2026-12-29T20:00:00Z
---

## Context
The burst of `organ/keyclick.rs` still plays on Pipe layers; the firmware sets up no noise source.

## Higher Goal
Organ parity (Pipe 2).

## Acceptance Criteria
- [x] Opt-in `--pipe-key-click off` with tests
- [x] Effect measured on the factory Pipe2 programs

## Out of Scope
Default change (D22), LLE and recording comparison.

## Summary of Changes
[pipe-key-click](../docs/research/pipe-key-click.md).
