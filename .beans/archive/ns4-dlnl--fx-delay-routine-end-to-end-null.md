---
# ns4-dlnl
title: 'FX: end to end null of the delay routine with kDlyFbkFilt and ping-pong'
status: completed
type: task
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context

The parts of the delay routine `0x1206B0` were ported one by one; no test compared the engine delay with the whole routine.

## Higher Goal

The native delay equals the firmware's.

## Acceptance Criteria

- [x] A null of the engine delay against the routine port, all four filters and ping-pong
- [x] Any structural difference found is ported opt-in

## Out of Scope

Default flips; the synth routine; Analog mode.

## Summary of Changes

`fx/tests_delay_routine_null.rs`, `fx/fw_delay_loop.rs` (`--fx-delay-loop-latency`), `docs/research/fx-delay-routine-null.md`.
