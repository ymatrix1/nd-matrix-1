---
# ns4-stgv
title: 'Plugin window scale in Live 12 and the stage panel view'
status: in-progress
type: bug
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context
In Ableton Live 12 the editor is blurry with auto-scale on and shrinks when it is switched off; other DAWs show it too small (issue #994). The user also wants the previous stage panel back, behind a button.

## Higher Goal
The plugin looks and measures like the standalone app in every host.

## Acceptance Criteria
- [x] A host factor below the DPI, a reopened view and a switched auto-scale keep the size (VST3 test host under Wine 9, 200 %).
- [x] `Stage` / `Modern` button in the app and the plugin; the choice is kept.
- [ ] Checked by hand in Ableton Live 12 on Windows, auto-scale on and off.

## Out of Scope
A sharp picture with auto-scale on (Windows does not allow it, D502). The deleted vector panel.

## Summary of Changes
`vendor/nih_plug_egui`, `nord-plugin` `editor/{draw,prefs,mod}.rs`, `nord-gui` `modern_ui/classic.rs`, `panel/baked_*.rs` and the displays they paint, D502 and D1207 follow-ups.
