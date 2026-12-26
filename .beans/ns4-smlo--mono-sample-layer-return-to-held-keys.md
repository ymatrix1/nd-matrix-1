---
# ns4-smlo
title: "Mono Sample layer: return to held keys on the ARM"
status: todo
type: task
priority: normal
created_at: 2026-12-26T10:00:00Z
updated_at: 2026-12-26T10:00:00Z
---

## Context
`E/Americana II` layer B (Sample, mono, low priority): the ARM sends no key word when the sounding key is released with higher keys held. Native returns to the next held key ([causes](../docs/research/arm-native-event-diff-causes.md)).

## Higher Goal
Mono note priority matches the firmware for Sample layers too.

## Acceptance Criteria
- [ ] ARM behaviour established with a bound sample
- [ ] Native matches it, or the difference is recorded as not reachable

## Out of Scope
Analog layers ([synth-voice-mode](../docs/research/synth-voice-mode.md)).

## Summary of Changes
None yet.
