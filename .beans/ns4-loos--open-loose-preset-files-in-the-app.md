---
# ns4-loos
title: 'App: open loose .ns4y, .ns4o, .ns4n, .ns4l and .ns4t files'
status: todo
type: feature
priority: normal
created_at: 2026-12-27T03:30:00Z
updated_at: 2026-12-27T03:30:00Z
---

## Context
`nord-core` reads all these files. The app opens `.ns4p`, `.npno`, `.sfz`, `.nsmp4` and backups or bundles (`crates/nord-gui/src/modern_ui/drop.rs`, `file_picker.rs`). Section presets are reachable only from inside a backup.

## Higher Goal
A user can open any file the Nord Sound Manager exports.

## Acceptance Criteria
- [ ] Drop and file picker load a single `.ns4y`, `.ns4o` or `.ns4n` into its section
- [ ] A single `.ns4l` loads like a program
- [ ] A single `.ns4t` applies the settings the app has, or says which it ignores
- [ ] Tests with synthetic fixtures

## Out of Scope
New file formats of other instruments.

## Summary of Changes
