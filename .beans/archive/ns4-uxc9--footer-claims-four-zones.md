---
# ns4-uxc9
title: 'Footer always says Zones: 4 (C3 / C4 / C5)'
status: completed
type: bug
priority: normal
created_at: 2026-12-26T16:30:00Z
updated_at: 2026-12-26T16:30:00Z
---

## Context
The status line was fixed text, wrong for any split, and showed Ctrl shortcuts in the plugin editor where they are off.

## Higher Goal
The footer says only true things.

## Acceptance Criteria
- [x] No static zone text; shortcuts only where they work (footer test).

## Out of Scope
Other findings of the same UX pass (docs/research/gui-ux-audit-2.md).

## Summary of Changes
Removed the zone text (the rail above the keys shows zones); shortcuts hint follows app_shortcuts.
