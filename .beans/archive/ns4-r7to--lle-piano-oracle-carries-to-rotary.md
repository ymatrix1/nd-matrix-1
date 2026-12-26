---
# ns4-r7to
title: 'LLE: the piano oracle carries To Rotary'
status: completed
type: task
priority: normal
tags:
    - lle
created_at: 2026-12-25T17:00:00Z
updated_at: 2026-12-25T17:00:00Z
parent: ns4-tg1t
---

## Context
The piano oracle configuration loaded no rotary, so piano To Rotary programs (Rotor Clav, Rotor EP) were silent with effects on.

## Higher Goal
Every factory program can be compared with the LLE.

## Acceptance Criteria
- [x] The firmware path of the To Rotary signal is named from the images
- [x] Opt-in route with tests, default unchanged
- [x] Both programs are compared rows in the census

## Out of Scope
The firmware routing (mixed piano and synth, `ns4-87q2`), native rotary changes.

## Summary of Changes
`nord_lle::rotary_loop`, `lle_engine_run --fx-to-rotary`, `tools/lle_to_rotary.py` (`NS4_LLE_TO_ROTARY=1`), [lle-piano-to-rotary](../docs/research/lle-piano-to-rotary.md).
