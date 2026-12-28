---
# ns4-pxpf
title: 'Modern UI: pixel grid pass (margins, gutters, centre lines)'
status: completed
type: task
priority: high
created_at: 2026-12-27T14:00:00Z
updated_at: 2026-12-27T14:00:00Z
parent: ns4-uiep
---

## Context
Owner, 2026-12-27: "we also have to align things to be pixel perfect like an expensive professional industry plug-in" (translated from Portuguese). PR 1833 aligned the bays; this pass measures every rectangle of that layout.

## Higher Goal
The existing UI looks finished and stays that way.

## Acceptance Criteria
- [x] Audit of margins, gutters, centre lines, control heights and text clipping
- [x] Fixes on the current theme, no control changes section
- [x] A geometry test per defect that fails without the fix
- [x] Before and after screenshots at scale 2
- [ ] Owner has seen the screenshots (before merge)

## Out of Scope
A redesign, themes (separate PR), hit targets under 24 pt.

## Summary of Changes
Thirteen defects fixed (audit section 6): card margin and gutter, Effects and Synth overflow, layer strips, top bar centre line, scene and layer buttons, select faces, footer status line. The geometry harness now applies the app theme.
