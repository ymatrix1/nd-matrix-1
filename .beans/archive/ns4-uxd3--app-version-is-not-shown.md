---
# ns4-uxd3
title: 'The app version is shown nowhere in the plugin editor'
status: completed
type: bug
priority: normal
created_at: 2026-12-26T16:30:00Z
updated_at: 2026-12-26T16:30:00Z
---

## Context
A user reporting issue 1779 could not find the version in the plugin editor or the gear pages.

## Higher Goal
A report can name the build it is about.

## Acceptance Criteria
- [x] Settings > System shows the version in the plugin editor and the standalone (settings test).

## Out of Scope
Other findings of the same UX pass (docs/research/gui-ux-audit-2.md).

## Summary of Changes
branding::VERSION_LINE and an About card.
