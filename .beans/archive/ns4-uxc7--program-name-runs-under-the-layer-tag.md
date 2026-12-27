---
# ns4-uxc7
title: 'Long program names run under the Split / Layer tag'
status: completed
type: bug
priority: normal
created_at: 2026-12-26T16:30:00Z
updated_at: 2026-12-26T16:30:00Z
---

## Context
The name in the preset pill was painted with no width limit, under the tag and past the chevron.

## Higher Goal
The name stays readable.

## Acceptance Criteria
- [x] The name is cut before the tag; a 16 character name fits (shell test).

## Out of Scope
Other findings of the same UX pass (docs/research/gui-ux-audit-2.md).

## Summary of Changes
Elided name; the tag reads Split or Layer and is narrower. The pill keeps its width so the plugin top bar does not wrap.
