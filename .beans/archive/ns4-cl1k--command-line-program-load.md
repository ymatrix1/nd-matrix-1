---
# ns4-cl1k
title: 'A program file named on the command line loads its sounds'
status: completed
type: bug
priority: normal
created_at: 2026-12-27T16:00:00Z
updated_at: 2026-12-28T15:00:00Z
---

## Context
A program loaded in the v0.1.19 app seemed only partly loaded: `nd-matrix-1 file.ns4p` applied it without its pianos and samples (drag and drop was right).

## Higher Goal
A program loaded from a file plays with the sounds it names.

## Acceptance Criteria
- [x] A program file named on the command line opens with the loader of a dropped one, after the backups.
- [x] A test on a synthetic backup gets the piano and the sample loaded, and fails if the open moves back before the backups.
- [x] Before and after screenshots on synthetic data (`docs/img/gui/command-line-program-{before,after}.png`).

## Out of Scope
- The synthetic B3 key click: switching it off by default was rejected (D1945).
- Porting the firmware click: a separate PR, not started here.
- `ns4 render-patch file.ns4p` without `--backup` ignores the saved library.

## Summary of Changes
- `nord-gui/src/startup_files.rs` (new): opens the backups, then the command line program with `open_cbin_file`.
- `docs/specs/cbin-and-presets.md`: says which path the command line file takes.
