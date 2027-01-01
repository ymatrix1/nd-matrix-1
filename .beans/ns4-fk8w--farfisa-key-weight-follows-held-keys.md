---
# ns4-fk8w
title: 'Farfisa stage: the key weight follows the number of held keys'
status: completed
type: bug
priority: normal
created_at: 2026-12-29T18:00:00Z
updated_at: 2026-12-29T18:00:00Z
---

## Context
The opt-in Farfisa processor gave every held key `1/48`; the firmware lowers it with more keys.

## Higher Goal
Organ parity (Farfisa).

## Acceptance Criteria
- [x] Law read from the ARM and checked for 1 to 18 keys, pressed and released
- [x] Ported with tests, no allocation on the audio path
- [x] Before and after and CPU measured

## Out of Scope
Default change, layer B count, Pipe and B3 weights.

## Summary of Changes
`organ/farfisa_key_law.rs`, `tools/arm_farfisa_keys.py`, [organ-farfisa-key-count](../docs/research/organ-farfisa-key-count.md).

## Update 2026-12-30

Measured to 63 held keys and on two layers ([organ-farfisa-key-count](../docs/research/organ-farfisa-key-count.md)).
