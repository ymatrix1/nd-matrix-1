---
# ns4-fg13
title: 'Settings (.ns4t): no field is decoded or loaded; ns4_inspect reads it as an FX block'
status: completed
type: task
priority: normal
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
[Note](../docs/research/file-feature-gaps.md): the backup holds one `Settings.ns4t` (76 byte payload) with the system, pedal and MIDI settings. `tools/ns4_inspect.py` decodes it with the FX layout, which is wrong.

## Higher Goal
A restored backup brings its global settings.

## Acceptance Criteria
- [x] Field layout recorded from the firmware
- [x] `ns4_inspect.py` stops reading it as FX
- [x] Loaded into `engine/settings.rs`

## Out of Scope
Menu UI.

## Summary of Changes
Layout from `Buffer_kSysCom` and the edit table widths, matching the factory file's firmware defaults ([settings-file](../../docs/research/settings-file.md)). `ns4_inspect.py` prints the settings. System, sound and output settings load into the engine (`GlobalSettings::with_file`, `OutputRouting::with_file`) from a `.ns4t` or the open backup. MIDI and pedal settings are not loaded: their value codings are not checked against the menus.

## Triage 2026-12-29

State at main `48c07c6b`: open PR #1981. Settings.ns4t decoded and loaded.
