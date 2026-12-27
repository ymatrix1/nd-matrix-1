---
# ns4-loos
title: 'App: open loose .ns4y, .ns4o, .ns4n, .ns4l and .ns4t files'
status: completed
type: feature
priority: normal
created_at: 2026-12-27T03:30:00Z
updated_at: 2026-12-27T11:45:00Z
---

## Context
`nord-core` reads all these files. The app opens `.ns4p`, `.npno`, `.sfz`, `.nsmp4` and backups or bundles (`crates/nord-gui/src/modern_ui/drop.rs`, `file_picker.rs`). Section presets are reachable only from inside a backup.

## Higher Goal
A user can open any file the Nord Sound Manager exports.

## Acceptance Criteria
- [x] Drop and file picker load a single `.ns4y`, `.ns4o` or `.ns4n` into its section
- [x] A single `.ns4l` loads like a program
- [x] A single `.ns4t` applies the settings the app has, or says which it ignores
- [x] Tests with synthetic fixtures

## Out of Scope
New file formats of other instruments.

## Summary of Changes

One shared open path (`modern_ui/drop.rs` `open_loose_file`, `library/loose_file.rs`) for dropped and picked single files; the CBIN header tag decides. `.ns4o`, `.ns4n`, `.ns4y` load into their section; `.ns4p` and `.ns4l` load as the running program, with sounds from the open banks. `.ns4t` is validated and reported as ignored in full: its layout is not decoded (`ns4-fg13`). Also fixed: a picked `.ns4p` or `.nsmp4` was opened as a backup and failed. Spec: `docs/specs/cbin-and-presets.md` section 2.4.
