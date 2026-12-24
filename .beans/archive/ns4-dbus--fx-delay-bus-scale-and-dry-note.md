---
# ns4-dbus
title: 'FX: measure the bus scale and the dry-note colouring of the delay feedback effects'
status: completed
type: task
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context

The delay feedback ports and `delay_line` rest on two ASSUMED points: dry-note colouring and the engine sample scale being the bus scale.

## Higher Goal

The native delay and its feedback effects equal the firmware's.

## Acceptance Criteria

- [x] ARM-linked chain shows what follows the delay for `CHOR` and `SPACE`
- [x] Gain after the bus measured, and the delay's sensitivity to the scale
- [ ] The absolute bus scale (not settled: two measurements disagree; level chain, `ns4-lvc1`)

## Out of Scope

Default flips; the level chain.

## Summary of Changes

`tools/lle_fx_bus.py`, `fx/tests_delay_bus_scale.rs`, `docs/research/fx-delay-bus-and-colour.md`.
