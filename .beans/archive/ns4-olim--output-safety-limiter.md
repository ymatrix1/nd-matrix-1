---
# ns4-olim
title: 'Output safety limiter on the Main and Sub pairs, on by default'
status: completed
type: task
priority: high
created_at: 2026-12-24T12:00:00Z
updated_at: 2026-12-24T12:00:00Z
parent: ns4-4qrk
---

## Context
Audio clicks and the master bus hard clips at 0 dBFS (as the firmware does). The owner asked for a limiter, on by default and documented.

## Higher Goal
Never clip, while keeping the causes visible so they can be fixed.

## Acceptance Criteria
- [x] Bit identical below full scale; never above it; Main and Sub pairs
- [x] Opt-out, covered by `--legacy-all`; kept by the GUI and the plugin
- [x] `--firmware-master-stage` still hard clips
- [x] Would-clip frame counter kept
- [x] Spec, decision, list of programs on which it acts

## Out of Scope
Fixing the level staging that makes programs go over.

## Summary of Changes
`fx/output_limiter.rs`, `MasterBus`, `FirmwareOptions::output_limiter`, plugin `fwx_output_limiter`, spec `output-limiter.md`.
