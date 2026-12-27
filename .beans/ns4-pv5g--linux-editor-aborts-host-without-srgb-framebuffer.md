---
# ns4-pv5g
title: 'Linux: editor aborts the host where GLX has no sRGB framebuffer'
status: completed
type: bug
created_at: 2026-12-26T23:20:00Z
updated_at: 2026-12-26T23:20:00Z
parent: ns4-xc5n
---

## Context
`pluginval` 1.0.4 on the Linux VST3 under `xvfb-run` aborted the process when it opened the editor.

## Higher Goal
The plugin never takes its host down.

## Acceptance Criteria
- [x] `pluginval --strictness-level 10` opens the editor and passes under `xvfb-run`

## Out of Scope
- A host abort on other GL context failures (upstream baseview panics)

## Summary of Changes
- Linux GL config asks for `srgb: false` (`vendor/nih_plug_egui/src/editor.rs`), recorded in `README-VENDORED.md` and `docs/HOST_COMPATIBILITY.md` 7.13.
