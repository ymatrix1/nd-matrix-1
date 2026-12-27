---
# ns4-uxd1
title: 'Reopened project plays its sound but the editor shows defaults (issue 1779)'
status: completed
type: bug
priority: normal
created_at: 2026-12-26T16:30:00Z
updated_at: 2026-12-26T16:30:00Z
---

## Context
The editor state is created before the host restores the project and never read the saved sound.

## Higher Goal
The panel shows what the instance plays, so a touched control does not surprise.

## Acceptance Criteria
- [x] After restore the panel shows the program name, organ, piano, synth and effects values; no parameter is written (editor/restore_view_tests.rs).

## Out of Scope
Other findings of the same UX pass (docs/research/gui-ux-audit-2.md).

## Summary of Changes
show_saved_sound per frame; name_sounds for bank names; panel knobs follow loaded programs; daw-plugin spec.
