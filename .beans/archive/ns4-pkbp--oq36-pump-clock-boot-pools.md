---
# ns4-pkbp
title: 'OQ36: PUMP clock word with the boot pools LLE, and is --pump-clock-law ready to be a default'
status: completed
type: task
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context

OQ36 asked for an LLE run with `NS4_LLE_BOOT_POOLS=1` (D312). `docs/research/audio-remaining.md` row 17 asked about the `--pump-clock-law` default.

## Higher Goal

The native PUMP ducks in the phase the firmware does.

## Acceptance Criteria

- [x] LLE runs with and without the boot pools compared by a committed command.
- [x] Evidence for the default reported; no flip made here.

## Out of Scope

Porting the restart for `MasterClockKbdSync` = 2; flipping the default (#1314).

## Summary of Changes

`tools/lle_pump_clock.py`, `docs/research/pump-clock-boot-pools.md`. The pools do not change the word. The firmware restarts it on a key when `MasterClockKbdSync` = 2, which corrects D316.
