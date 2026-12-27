---
# ns4-ppnl
title: Panel Assigned pedal follows the lit panel functions (opt-in)
status: completed
type: feature
priority: normal
created_at: 2026-12-27T00:00:00Z
updated_at: 2026-12-27T00:00:00Z
---

## Context

Triple Pedal audit: "Panel Assigned" drove one fixed target (Layer Scene II, or PEDAL TAP), never
the Synth Vibrato PED or Pump PED selected on the panel.

## Higher Goal

The Panel Assigned setting of the manual (OS v1.6x p.60) works from the panel.

## Acceptance Criteria

- [x] With `--pedal-follows-panel` the pedal drives PEDAL TAP, Vibrato PED and Pump PED as lit
- [x] Off by default, unchanged
- [x] Tests and spec

## Out of Scope

A firmware trace; a Layer Scene II Pedal panel switch.

## Summary of Changes

`engine/pedal_panel.rs` and the `--pedal-follows-panel` switch.
