---
# ns4-trmc
title: 'Output trim control in the settings drawer'
status: completed
type: feature
priority: normal
created_at: 2026-12-27T00:00:00Z
updated_at: 2026-12-28T18:00:00Z
---

## Context
Owner report: the plugin sounds much quieter than videos. The engine and the plugin have `outx_trim_1..4`, with no panel control.

## Higher Goal
Let the player raise or lower the output without moving the firmware level.

## Acceptance Criteria
- [x] Slider for outputs 1-2, -12..+12 dB, default 0 (bit identical)
- [x] Plugin writes the existing host parameters
- [x] Headroom and limiter figures
- [x] Owner decides whether to take it (taken: PR #1933 merged 2026-12-27; no separate owner comment or decision file)

## Out of Scope
Level defaults; persistence in the standalone app.

## Summary of Changes
`modern_ui/overlays/output_trim.rs`, edit `emu.output_trim`, plugin mapping and read-back, spec, research note.

Triage 2026-12-28 (main `7398e4a6`): delivered by PR #1933 (`modern_ui/overlays/output_trim.rs`, card in `overlays/settings.rs`, `docs/specs/effects-and-routing.md` 2.10). The merge is the only record of the owner taking it.
