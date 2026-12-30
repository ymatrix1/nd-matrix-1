---
# ns4-q2rk
title: 'E2E: desktop audio device open, failure and switch'
status: todo
type: task
priority: normal
created_at: 2026-12-29T04:00:00Z
updated_at: 2026-12-29T04:00:00Z
---

## Context
`nord-gui/src/audio/{output,io,probe,midi_out}.rs` have 11 to 46 % line coverage and `main.rs` 17 % ([test-coverage-2026-12-29](../docs/research/test-coverage-2026-12-29.md)). A failure here is silence or no start on the player's machine.

## Higher Goal
The standalone app starts and makes sound, or says why not.

## Acceptance Criteria
- [ ] The device layer can be driven by a fake host and device.
- [ ] Tests cover: no device, unsupported rate or buffer, stream error while running, device switch.
- [ ] Each case leaves the UI usable and shows a message.

## Out of Scope
Real driver testing (ASIO, WASAPI, CoreAudio).

## Summary of Changes
