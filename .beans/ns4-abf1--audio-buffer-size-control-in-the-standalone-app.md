---
# ns4-abf1
title: Audio buffer size control in the standalone app
status: completed
type: task
priority: normal
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context

The device buffer size could only be set with `--audio-buffer <frames>`.

## Higher Goal

A player can trade latency against dropouts from the app itself.

## Acceptance Criteria

- [x] Settings > Audio offers the driver default and common sizes inside the device range.
- [x] Applies while running, keeping the engine; says so when it can only apply at the next start.
- [x] Persists across restarts; `--audio-buffer` wins.
- [x] Shows the size in use and a rejected size.
- [x] No allocation, lock or I/O added on the audio path.

## Out of Scope

The DAW plugin (the host sets its buffer).

## Summary of Changes

`audio/output.rs` (stream thread, moved out of `io.rs`), `audio/handoff.rs` (engine hand-back), `audio/buffer_ui.rs` (control), `audio_buffer_frames` in `modern_ui.json`, spec `docs/specs/gui-audio.md`.
