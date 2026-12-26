---
# ns4-blkg
title: 'B3 Bass: tonewheel leakage routine, opt-in'
status: completed
type: task
priority: normal
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context
The Bass stage wrote what the ARM's key routines write, not what the periodic leakage routine `0xC00BD9E0` adds to the window words (organ-bass-allocator s5).

## Higher Goal
The opt-in Bass stage writes every window word the instrument's ARM writes.

## Acceptance Criteria
- [x] Routine decoded: modes, sources, shifts, period
- [x] Python model equal to the ARM with the routine running, all three Tonewheel Modes
- [x] Rust port behind `--b3-bass-leak on`, matrix read from the user's OS file (v1.66, v1.68)
- [x] Default audio unchanged, affected factory programs counted

## Out of Scope
Mode 3 and Click Level High of the routine, hardware capture, default change.

## Summary of Changes
`organ/b3_bass_leak.rs`, the flag, the oracle's `--leak`, research s5.
