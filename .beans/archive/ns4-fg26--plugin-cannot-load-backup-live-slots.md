---
# ns4-fg26
title: 'Plugin cannot load the Live slots of a backup'
status: completed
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
- [x] Live slots loadable in the plugin

## Out of Scope
Loose preset files.

## Summary of Changes
The context had changed: since the Modern UI, no host had a control for `import_live_slots` (the old library bar is gone). Settings, Library & Firmware has "Load Live slots from the backup" now; the plugin editor draws the same screen. **Export backup** also lost its control and is not part of this bean.

## Triage 2026-12-29

State at main `48c07c6b`: open PR #1976. Restore the Load Live slots control.
