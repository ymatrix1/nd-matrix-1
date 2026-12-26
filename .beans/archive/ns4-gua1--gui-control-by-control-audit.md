---
# ns4-gua1
title: 'GUI audit: validate every control of the app and plugin editor'
status: completed
type: task
priority: high
created_at: 2026-12-24T00:00:00Z
updated_at: 2026-12-24T00:00:00Z
---

## Context
The owner asked for a control-by-control revision of the GUI (standalone app and plugin editor).

## Higher Goal
Every control does what it says, shows its state back and survives a restart or project reload.

## Acceptance Criteria
- [x] Research doc with a checklist table for every control, with how each row was checked
- [x] Fixes as small draft PRs grouped by area, each with a test that fails without the fix
- [x] No DSP default changes

## Out of Scope
The App updates buttons and the release check (another session); real MIDI devices, audio devices and DAW hosts.

## Summary of Changes

`docs/research/gui-audit.md`; draft fix PRs #1507, #1509, #1510, #1515, #1516, #1519. All six merged on 2026-12-24.
