---
# ns4-hs7t
title: 'Host ABI tests: project state, automation and editor reopen'
status: completed
type: task
created_at: 2026-12-27T02:00:00Z
updated_at: 2026-12-27T02:00:00Z
parent: ns4-xc5n
---

## Context
Host behaviour of project save and reload, automation and editor reopen had little automated coverage.

## Higher Goal
The plugin behaves in a DAW project (bean `ns4-4ok5`).

## Acceptance Criteria
- [x] Every parameter round trips through VST3 and CLAP state
- [x] Every parameter takes automation in both formats
- [x] A loaded program stays in the project in both formats
- [x] The editor reopens in both formats, and at the saved size in VST3

## Out of Scope
- AU, a real DAW, the editor display after reload (issue #1779), host-driven resize

## Summary of Changes
- `crates/nord-plugin/tests/host_{state_vst3,state_clap,editor}.rs` with shared hosts in `tests/support/`; an Xvfb step in the CI Rust job; `docs/HOST_COMPATIBILITY.md` 7.14.
