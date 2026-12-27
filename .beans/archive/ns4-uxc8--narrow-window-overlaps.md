---
# ns4-uxc8
title: 'CLEAR under LIVE and banner text under its button at 720 px'
status: completed
type: bug
priority: normal
created_at: 2026-12-26T16:30:00Z
updated_at: 2026-12-26T16:30:00Z
---

## Context
At the minimum window size the ribbon's right group covered CLEAR and the setup banner text ran under Open Quick Setup.

## Higher Goal
Nothing overlaps at any supported size.

## Acceptance Criteria
- [x] CLEAR clears LIVE, Scene, Split and Transpose, and the banner text ends before its button, at 720, 900 and 1360 px (shell test).

## Out of Scope
Other findings of the same UX pass (docs/research/gui-ux-audit-2.md).

## Summary of Changes
The ribbon group takes its own row when needed; the banner text wraps.
