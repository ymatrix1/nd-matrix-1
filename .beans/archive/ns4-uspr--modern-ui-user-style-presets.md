---
# ns4-uspr
title: 'Modern UI: user style presets'
status: completed
type: task
priority: high
created_at: 2026-12-27T16:20:00Z
updated_at: 2026-12-29T01:00:00Z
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
- [x] Owner confirms the reading of "custom presets" (D1926, accepted by the owner on the screenshots (relayed))

## Out of Scope
Sound presets, import/export, colours beyond the eight listed.

## Summary of Changes
`theme/skin/user.rs`, `theme/skin/store.rs`, Settings > Appearance.

Triage 2026-12-29 (main `48c07c6b`): Delivered by #1926 (`theme/skin/user.rs`, `store.rs`). D1926 states the UI style reading of "custom presets"; #1994 records the acceptance, relayed by the orchestrating session.
