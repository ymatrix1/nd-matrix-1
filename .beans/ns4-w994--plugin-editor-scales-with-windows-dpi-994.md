---
# ns4-w994
title: 'Plugin editor scales with the Windows DPI (#994)'
status: in-progress
type: bug
created_at: 2026-12-21T00:00:00Z
updated_at: 2026-12-21T00:00:00Z
---

## Context
Issue #994: in DAWs on Windows the editor is tiny (Sandyne) or far larger than its window (Ableton 12), while the standalone app looks right.

## Higher Goal
The plugin editor has the same size on screen as the standalone app.

## Acceptance Criteria
- [ ] Without a host scale factor, the editor uses the monitor DPI on Windows (D433). Coded; not run on Windows.
- [ ] The editor is not larger than the monitor's work area when it opens. Coded; not run on Windows.
- [x] Unit tests for the scale, the screen limit and the reported size.
- [ ] Checked by hand on Windows in Ableton Live (auto-scale on and off) and Sandyne.

## Out of Scope
Host-driven resizing; macOS and Linux scaling.

## Summary of Changes
`vendor/nih_plug_egui` (`dpi.rs`, `editor.rs`, `lib.rs`), `nord-plugin` editor tests, D433, `daw-plugin.md`, `plugin-editor.md`.
