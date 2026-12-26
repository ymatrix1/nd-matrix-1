---
# ns4-b3so
title: 'B3: firmware scanner on the default drawbar sum, opt-in'
status: completed
type: task
priority: normal
created_at: 2026-12-25T00:00:00Z
updated_at: 2026-12-25T00:00:00Z
parent: ns4-lle1
---

## Context
The exact B3 path (`--b3-processor on --b3-scanner on`) is over the block budget, also with `--b3-processor-fast on`. The default B3 is 3.8 dB (median colour) from the LLE with the rotary off.

## Higher Goal
A B3 close to the firmware path that runs in real time.

## Acceptance Criteria
- [x] Where the gap sits is measured
- [x] Opt-in model with coefficients from the user's OS file only
- [x] Table on the factory B3 programs against the LLE and the exact path (colour, level, width)
- [x] CPU per 128 frame block against the default and the exact path
- [x] A/B render instructions

## Out of Scope
Default change (owner's listening call). B3 Bass layers. Vox and Farfisa vibrato.

## Summary of Changes
`--b3-scanner-only on` runs the scanner sections of processor `0x121E2B` on the default drawbar sum (D1580, [organ-b3-scanner-only](../../docs/research/organ-b3-scanner-only.md)). Three bench scenarios.
