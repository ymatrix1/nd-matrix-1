---
# ns4-trmc
title: 'Output trim control in the settings drawer'
status: in-progress
type: feature
priority: normal
created_at: 2026-12-27T00:00:00Z
updated_at: 2026-12-27T00:00:00Z
---

## Context
Owner report: the plugin sounds much quieter than videos. The engine and the plugin have `outx_trim_1..4`, with no panel control.

## Higher Goal
Let the player raise or lower the output without moving the firmware level.

## Acceptance Criteria
- [x] Slider for outputs 1-2, -12..+12 dB, default 0 (bit identical)
- [x] Plugin writes the existing host parameters
- [x] Headroom and limiter figures
- [ ] Owner decides whether to take it

## Out of Scope
Level defaults; persistence in the standalone app.

## Summary of Changes
`modern_ui/overlays/output_trim.rs`, edit `emu.output_trim`, plugin mapping and read-back, spec, research note.
