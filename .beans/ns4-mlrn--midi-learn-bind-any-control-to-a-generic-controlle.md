---
# ns4-mlrn
title: 'MIDI learn: bind any control to a generic controller'
status: in-progress
type: feature
priority: normal
created_at: 2026-12-27T02:00:00Z
updated_at: 2026-12-27T02:00:00Z
---

## Context

Most users play with a generic MIDI controller, not the Stage 4 panel. The engine only answers the firmware CC map.

## Higher Goal

Any control of the Modern UI can be bound to a physical control, in the standalone app and the plugin.

## Acceptance Criteria

- [x] Mapping core with tests: sources, ranges, invert, override, learn, allocation-free table
- [x] Standalone: applied to MIDI input, saved and restored with the settings (first 10 controls)
- [ ] Every other control is bindable
- [ ] Plugin: applied in `process()`, saved and restored with the plugin state
- [ ] Modern UI: right click or learn mode on a control, editable list, clear

## Out of Scope

14-bit CC and NRPN sources; mapping notes.

## Summary of Changes

- `crates/nord-core/src/midi_learn/` and spec `midi-and-control.md` section 6.
- `crates/nord-gui/src/midi_learn/`: standalone runtime, settings field `midi_map`.
