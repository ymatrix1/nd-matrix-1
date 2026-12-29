---
# ns4-t994
title: 'Text size up to 300 % for editors a host does not scale (issue 994)'
status: completed
type: bug
priority: high
created_at: 2026-12-27T16:00:00Z
updated_at: 2026-12-27T16:00:00Z
---

## Context
Issue #994 (standalone looks right, the plugin UI is small). One of its screenshots shows a host that draws the editor unscaled on a high DPI screen; text size stopped at 140 %.

## Higher Goal
The plugin UI can be made as large as the standalone's on any screen.

## Acceptance Criteria
- [x] Text size up to 300 %
- [x] Above 140 % the applied zoom keeps the layout at least 720 x 520 points
- [x] Unit tests and before/after screenshot
- [ ] Reporter or owner confirms in the host

## Out of Scope
The clipped and blurry editor in Ableton Live (D502, waiting for a retest), automatic host scaling.

## Summary of Changes
`shortcuts::SCALE_RANGE` and `applied_zoom`; persistence and the Settings slider use the same range.
