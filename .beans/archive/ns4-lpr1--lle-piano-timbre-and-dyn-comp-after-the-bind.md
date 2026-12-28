---
# ns4-lpr1
title: LLE piano Timbre and Dyn Comp after the stand-in bind
status: completed
type: bug
created_at: 2026-12-27T19:00:00Z
updated_at: 2026-12-27T19:00:00Z
---

## Context

The LLE piano rose about 10 dB more than the native core from velocity 30 to 127 (factory program A:28 Boxxx). Evidence: `docs/research/lle-piano-redeliver.md`.

## Higher Goal

The LLE is a usable reference for piano level comparisons.

## Acceptance Criteria

- [x] After the bind the firmware picks the piano's own Timbre family and takes the stored Dyn Comp.
- [x] A firmware test fails without the change.

## Out of Scope

Native defaults, re-running censuses, hardware checks, Soft Release and String Res.

## Summary of Changes

`nord_lle::piano_redeliver`, called by `Arm0::bind_piano`; synthetic and firmware tests; spec and research note.
