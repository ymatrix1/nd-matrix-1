---
# ns4-m9hd
title: 'E2E: the editor fits a 14 inch window vertically and in a smaller host window'
status: todo
type: task
priority: high
created_at: 2026-12-29T04:00:00Z
updated_at: 2026-12-29T04:00:00Z
---

## Context
Issue #1779 is open: at 85 % in the Tabs layout the reporter still sees the gear cut off and the organ drawbars clipped at the bottom. `editor/fit_tests.rs` checks only that nothing runs past the sides of the view, and says it cannot see a host window smaller than the view. `nord-gui/tests/ux_geometry.rs` uses a height of 1600, so height fit is not tested there.

## Higher Goal
Every control can be seen or scrolled to on a 14 inch screen.

## Acceptance Criteria
- [ ] For the window sizes of `fit_tests.rs` and each tab, every control is inside the clip rectangle or reachable by scrolling, vertically too.
- [ ] A host-level test opens the editor in a parent smaller than the requested size and checks what the editor asks for and draws.
- [ ] The new test fails on the reported case before the fix.

## Out of Scope
The fix itself; Windows HiDPI scale (bean `ns4-sg94`, issue #994).

## Summary of Changes
