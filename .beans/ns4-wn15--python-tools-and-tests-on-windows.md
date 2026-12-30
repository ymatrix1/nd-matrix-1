---
# ns4-wn15
title: 'Python tools and tests that failed in the Windows gated run'
status: in-progress
type: bug
priority: normal
created_at: 2026-12-28T23:50:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-4qrk
---

## Context
The Windows gated run of 2026-12-28 (pull request 1990) reported 14 Python failures and 1 Rust snapshot failure. All 15 pass on Linux on `main` at `55538a84`. No CI job runs the Python suite on Windows.

## Higher Goal
The suite and the scoring tools run on the owner's machine.

## Acceptance Criteria
- [x] Tool bugs fixed with tests that simulate Windows: `signal.SIGKILL`, symlinks in `lle_full_census`, the `replace` race in `lle_layer_slopes`, path ordering in `ns4_update_matrix`
- [x] Tests no longer need `/bin/sh` or `python3`, except the Linux `AppRun` test (skipped on Windows)
- [ ] Rerun on Windows
- [ ] `every_component_matches_its_snapshot` rerun on Windows with current `main`
- [ ] The other `symlink_to` calls in `tools/` census scripts

## Out of Scope
A Windows Python job in CI.

## Summary of Changes
See the pull request. Not verified on Windows.

## Triage 2026-12-29

State at main `48c07c6b`: partial. Windows rerun and the other symlink_to calls.
