---
# ns4-i197
title: 'Piano: keys without a damper ring on (issue 1977)'
status: completed
type: bug
priority: normal
created_at: 2026-12-28T00:00:00Z
updated_at: 2026-12-28T00:00:00Z
---

## Context

Issue 1977: no audible string resonance, above all on the high notes.

## Higher Goal

The top of the piano behaves as the instrument's firmware does.

## Acceptance Criteria

- [x] Cause reproduced offline and compared with the ARM and the LLE
- [x] Keys without a damper ring on, with an opt-out, a decision and tests

## Out of Scope

Making the firmware String Res voices the default; contacting the reporter.

## Summary of Changes

`piano/top_keys.rs`, `tools/arm_piano_top_keys.py`, `docs/research/piano-top-keys.md`.
