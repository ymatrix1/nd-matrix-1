---
# ns4-sr30
title: String sample special release of OS v1.30
status: completed
type: task
created_at: 2026-12-27T00:00:00Z
updated_at: 2026-12-27T00:00:00Z
---

## Context

OS v1.30 added a special release behaviour for String samples that support it. An audit found no port.

## Higher Goal

The engine can play what the firmware plays on key up.

## Acceptance Criteria

- [x] Sample flag and curves identified and checked on the ARM loader
- [x] DSP law read and checked on the full machine
- [x] Opt-in port with tests and spec updates

## Out of Scope

Flipping the default, a hardware comparison, the per key Amp release time shift.

## Summary of Changes

`cbin/sample_string_release.rs`, `synth/string_release.rs`, `--sample-string-release`, `tools/sty_string_release.py`, `docs/research/sample-string-release.md`.
