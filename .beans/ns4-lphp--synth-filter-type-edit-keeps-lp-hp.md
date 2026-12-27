---
# ns4-lphp
title: 'Synth: picking a filter type keeps the LP+HP stage of a loaded program'
status: completed
type: bug
priority: high
created_at: 2026-12-27T18:00:00Z
updated_at: 2026-12-27T18:00:00Z
---

## Context
A program of raw filter type 3 (LP+HP, 40 factory programs) sets `SynthLayer::filter_raw3`. The app, host and GROUP edits changed only `filter_model`, so the stage kept running whatever type was picked; STORE after picking LP12 wrote LP+HP again. The NRPN path already cleared the flag.

## Higher Goal
The picked filter type is the one heard and stored.

## Acceptance Criteria
- [x] A panel, host or GROUP type edit leaves or copies LP+HP (tests)
- [x] STORE writes the type that plays

## Out of Scope
An LP+HP chip (ns4-ctrl).

## Summary of Changes
`SynthLayer::select_filter_model`, `synth_params_export`.
