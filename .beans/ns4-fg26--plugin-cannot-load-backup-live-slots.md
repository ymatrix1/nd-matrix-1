---
# ns4-fg26
title: 'Plugin cannot load the Live slots of a backup'
status: todo
type: task
priority: low
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
[Note](../docs/research/file-feature-gaps.md): the standalone GUI offers Load Live slots; `nord-plugin` has no reader for the 8 `.ns4l` entries.

## Higher Goal
Both hosts reach the same backup content.

## Acceptance Criteria
- [ ] Live slots loadable in the plugin

## Out of Scope
Loose preset files.

## Summary of Changes
None yet.

## Triage 2026-12-29

State at main `48c07c6b`: open PR #1976. Restore the Load Live slots control.
