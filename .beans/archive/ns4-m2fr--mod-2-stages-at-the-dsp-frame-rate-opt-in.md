---
# ns4-m2fr
title: Mod 2 stages at the DSP frame rate (opt-in)
status: completed
type: task
priority: normal
created_at: 2026-12-23T06:30:00Z
updated_at: 2026-12-23T06:30:00Z
---

## Context

The ported Mod 2 stages run at the 48 kHz chain rate with filter words meant for 43,402.34 Hz, so their corners sit 1.106 times high.

## Higher Goal

The native core matches the firmware, with the LLE as oracle. No default changes.

## Acceptance Criteria

- [x] `--fx-mod2-fw-rate` runs the Mod 2 stages at the DSP frame rate behind the rate converter.
- [x] A test holds the response at 48 kHz against the stage at the frame rate, with and without the switch.
- [x] Off by default, not in `ALL`; no allocation on the audio path.

## Out of Scope

Changing the default; a hardware recording; CPU measurement.

## Summary of Changes

`fx/fw_mod2_rate.rs`, the switch in `FirmwareFx` and `render_opts`, `docs/research/fx-mod2-fw-rate.md`, spec and census lines, decision D1309.
