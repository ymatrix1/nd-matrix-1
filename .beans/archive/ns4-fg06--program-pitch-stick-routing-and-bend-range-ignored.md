---
# ns4-fg06
title: 'Program pitch stick switches and Synth bend range are ignored by default'
status: completed
type: bug
priority: normal
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
[Census](../docs/research/feature-gap-census.md): 21 programs differ on a synth layer (stick off or range not 2), 14 on a piano layer. `program_performance` applies them.

## Higher Goal
Moving the pitch stick bends the layers the program says, by its range.

## Acceptance Criteria
- [x] Stick routing and range applied on load by default
- [x] Opt-out flag

## Out of Scope
KB Hold (ns4-khld).

## Summary of Changes
- `program_performance` on by default; `--legacy-program-performance` turns it off.
- The ARM run found the Synth bend curved above 2 semitones and `-12` / `-24` as downward ranges, not an inverted stick. Ported, `--legacy-synth-pstick-law` restores the old law.
- Organ and Piano bend unchanged. Organ pitch stick not run on the firmware.
