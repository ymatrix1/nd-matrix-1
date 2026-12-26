---
# ns4-b3sc
title: 'B3 key voices: compare the stage audio with the oracle'
status: todo
type: task
priority: normal
created_at: 2026-12-25T00:00:00Z
updated_at: 2026-12-26T00:00:00Z
parent: ns4-lle1
---

## Context
`--b3-voice-alloc on` (pull request 1453) writes what the ARM writes, word for word and voice record for voice record ([organ-b3-voice-alloc](../docs/research/organ-b3-voice-alloc.md)). The audio of the stage with the switch on has not been compared with the oracle pass.

## Higher Goal
A flip of the switch rests on a sample check, not only on equal inputs.

## Acceptance Criteria
- [ ] Stage output with `--b3-processor on --b3-voice-alloc on` compared with `sharc-pass` fed the same words, sample for sample, on held, repeated and released keys
- [ ] Any difference has a named cause or a fix with a test
- [ ] Result recorded in the research note

## Out of Scope
Default change (flips session). Tonewheel leakage on the B3 windows.

2026-12-26 sweep: left: all three criteria. [organ-b3-voice-alloc](../docs/research/organ-b3-voice-alloc.md) (PR #1453) still lists the stage output against `sharc-pass` as not checked.

## 2026-12-26
- Still true: the sample for sample comparison with `sharc-pass` has not been run.
- Against the LLE (third-octave colour, not samples), the switch moves the factory programs by at most about 1 dB, in both directions (method of [organ-census-2026-12-26](../docs/research/organ-census-2026-12-26.md), variant `--b3-voice-alloc on`: `NS4 Palette` 4.0 to 5.0, `The Gospel II` 4.5 to 5.4, `Vibra Spin Whl` 0.9 to 0.4).
