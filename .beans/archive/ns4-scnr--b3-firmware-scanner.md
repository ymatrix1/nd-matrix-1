---
# ns4-scnr
title: 'B3 stage: firmware vibrato / chorus scanner per program type, opt-in'
status: completed
type: task
priority: normal
created_at: 2026-12-23T05:00:00Z
updated_at: 2026-12-23T05:00:00Z
---

## Context
`organ/scanner.rs` is our own model; earlier notes said the type never reaches the DSP.

## Higher Goal
The native organ matches the firmware.

## Acceptance Criteria
- [x] The ARM routine that applies the type is found and run in the emulator for the six types
- [x] `--b3-scanner on` (default off) drives the stage from the program's type
- [x] Bit exact against `sharc-chain` for off and the six types (OS v1.66 and v1.68)

## Out of Scope
Default change, B3 Bass, Vox, Farfisa, a hardware comparison.

## Summary of Changes
`organ/b3_scanner.rs`, `tools/organ_b3_scanner.py`, research note, spec, D1261.
