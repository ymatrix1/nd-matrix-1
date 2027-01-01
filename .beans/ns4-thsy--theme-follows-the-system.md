---
# ns4-thsy
title: Theme follows the system by default, light otherwise
status: completed
type: task
created_at: 2026-12-30T00:00:00Z
updated_at: 2026-12-30T00:00:00Z
---

## Context
The AppImage catalog test passed on v0.1.21 and suggested following the system theme.

## Higher Goal
The app looks like the desktop it runs on.

## Acceptance Criteria
- [x] Default follows the system; light when it states no preference
- [x] A saved choice stays; Settings offers System, Light, Dark
- [x] Standalone and plugin editor
- [x] Unit and UI geometry tests; spec updated

## Out of Scope
Following changes while running where only the start-up query answers; `nord-manager`.

## Summary of Changes
`modern_ui/system_theme.rs`, persisted `light_mode` optional, per-context styling.
