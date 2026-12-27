---
# ns4-pdsy
title: Pedal and CC moves survive the plugin block sync
status: completed
type: bug
priority: normal
created_at: 2026-12-27T00:00:00Z
updated_at: 2026-12-27T00:00:00Z
---

## Context

Audit of the Triple Pedal behaviours. In the plugin, `process()` rewrote the Layer Scene, rotor
speed, mod wheel, control pedal and aftertouch from the host parameters every block.

## Higher Goal

Pedal functions work in the plugin as they do in the standalone app.

## Acceptance Criteria

- [x] A pedal Rotor Toggle, `CC8`, `CC108`, `CC1` and `CC11` stay after the block
- [x] A moved host parameter and a sound load still win
- [x] Tests and spec

## Out of Scope

The Master Clock tempo (the host transport's).

## Summary of Changes

`performed.rs` writes a shared field only when its parameter moved or nothing else moved the field.
