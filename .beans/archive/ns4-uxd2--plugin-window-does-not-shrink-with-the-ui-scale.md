---
# ns4-uxd2
title: 'A- in the plugin editor keeps a window that does not fit the screen (issue 1779)'
status: completed
type: bug
priority: normal
created_at: 2026-12-26T16:30:00Z
updated_at: 2026-12-26T16:30:00Z
---

## Context
A- rescaled the contents but never asked for a smaller window, so a window larger than the screen stayed so.

## Higher Goal
The editor can be made to fit a small screen.

## Acceptance Criteria
- [x] Below 100 % the window follows the UI scale, down to 720 x 520 (editor/window_scale.rs tests).

## Out of Scope
Other findings of the same UX pass (docs/research/gui-ux-audit-2.md).

## Summary of Changes
editor/window_scale.rs, one accessor in the vendored nih_plug_egui, plugin-editor doc.
