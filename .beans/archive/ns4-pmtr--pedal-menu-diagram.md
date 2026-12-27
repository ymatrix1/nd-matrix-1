---
# ns4-pmtr
title: Pedal menu shows the pedals being pressed
status: completed
type: feature
priority: low
created_at: 2026-12-27T00:00:00Z
updated_at: 2026-12-27T00:00:00Z
---

## Context

Triple Pedal audit: the instrument draws the pedals in the Pedal menu as they are pressed (manual
OS v1.6x p.60); the app did not.

## Higher Goal

The pedal setup shows that a pedal is connected and working.

## Acceptance Criteria

- [x] Three bars in the Pedal tab follow Left, Middle and Right
- [x] Test and spec

## Out of Scope

The plugin editor; the hardware OLED layout.

## Summary of Changes

`Telemetry::pedals` and `modern_ui/overlays/pedal_meter.rs`.
