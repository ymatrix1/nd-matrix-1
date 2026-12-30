---
# ns4-uicr
title: 'Modern UI: gap, overlap and height rules on every screen'
status: completed
type: task
priority: high
created_at: 2026-12-27T21:00:00Z
updated_at: 2026-12-27T21:00:00Z
parent: ns4-uiep
---

## Context
Owner, 2026-12-27 (translated from Portuguese): "the Reset button is stuck to the +6 dB; how do we make sure this does not happen" and "some buttons, tabs and so on also have different sizes, mainly vertically".

## Higher Goal
Spacing and sizes of the Modern UI cannot drift unnoticed, on any screen.

## Acceptance Criteria
- [x] Rules (minimum gap, no overlap, no clipped text, one height per control class) on every screen, settings tab and overlay, both themes, large text
- [x] One list of screens; a new screen or tab is picked up or fails
- [x] Failures listed in the audit, then fixed in shared components
- [x] Repository rule: new screens join the tests
- [x] Before and after screenshots
- [ ] Owner has seen the screenshots (before merge)

## Out of Scope
A redesign; unnamed controls, open drop-down lists, context menus and the update window.

## Summary of Changes
`modern_ui/screens.rs`, `tests/ux_consistency.rs` with `tests/shots/`, height tokens, `segment` and `text_field` components, theme spacing restored in the Settings content pane (audit section 7). No exception.
