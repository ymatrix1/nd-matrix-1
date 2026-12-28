---
# ns4-uspr
title: 'Modern UI: user style presets'
status: in-progress
type: task
priority: high
created_at: 2026-12-27T16:20:00Z
updated_at: 2026-12-27T16:20:00Z
parent: ns4-uiep
---

## Context
Owner, 2026-12-27: "Depending, the UI should support custom presets too." (translated from Portuguese). Read as user-defined UI style presets; sound programs are not meant.

## Higher Goal
The owner and users shape the look and keep it.

## Acceptance Criteria
- [x] Customise a style, save it under a name, switch between built-in and saved styles
- [x] Persisted in the app and the plugin settings
- [x] A bad file falls back safely
- [x] Tests and screenshots
- [ ] Owner confirms the reading of "custom presets"

## Out of Scope
Sound presets, import/export, colours beyond the eight listed.

## Summary of Changes
`theme/skin/user.rs`, `theme/skin/store.rs`, Settings > Appearance.
