---
# ns4-td37
title: Delete the unreachable classic-panel input model (TD-37)
status: completed
type: task
priority: normal
created_at: 2026-12-26T00:00:00Z
updated_at: 2026-12-26T00:00:00Z
---

## Context
`panel/` kept compiling the input model of the classic panel (removed in 6556cf61). `allow(dead_code)` and `pub` visibility hid it.

## Higher Goal
Tests cover what the app does.

## Acceptance Criteria
- [x] Methods, functions, constants and types without a production caller are deleted with their tests
- [x] The module-wide `allow(dead_code)` is gone and clippy passes
- [x] The plugin SECTION EDIT tests cover only what still runs
- [x] `control-inventory.md` and TECH_DEBT TD-37 updated

## Out of Scope
Written-but-never-read `pub` fields, unconstructed enum variants, any behaviour change.

## Summary of Changes
Deleted the unreachable code and tests under `crates/nord-gui/src/panel/`, including two test files that no module declared. Added small tests to files that lost all of theirs.
