---
# ns4-dl2a
title: Check the delay level stage of the synth and organ routines on the oracle
status: completed
type: task
created_at: 2026-12-23T06:00:00Z
updated_at: 2026-12-23T06:00:00Z
---

## Context
`--fx-delay-line` (148 factory programs with the delay on) took the block counts of the synth routine `0x1208AF` from its disassembly and assumed those of the organ routine `0x1208D9`. Only the piano routine had oracle vectors.

## Higher Goal
The native core matches the firmware, with the LLE as oracle.

## Acceptance Criteria
- [x] Level ratio, peak meters and packed line words of `0x1208AF` compared with the oracle
- [x] The same for `0x1208D9` (piano DSP image)
- [x] Unit tests run on short oracle vectors, no image needed
- [x] No default changes, `render_hash` unchanged

## Out of Scope
The FX bus scale of the engine samples (still ASSUMED), the Analog shaper, the organ routine's time words, flipping the default.

## Summary of Changes
`tools/fx_delay_level.py` and its tests; synth runs two blocks a call and organ one, as the native stage already does. Provenance tags and docs updated (`docs/research/fx-delay-line.md` s5).
