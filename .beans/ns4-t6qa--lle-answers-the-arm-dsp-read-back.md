---
# ns4-t6qa
title: 'LLE: answer the ARM DSP read-back (0xC0066E64) from the DSP memory'
status: todo
type: task
priority: normal
created_at: 2026-12-27T15:30:00Z
updated_at: 2026-12-27T15:30:00Z
---

## Context
`nord-arm` and the unicorn harnesses answer the read channel `0xC0066E64` with 0. The piano key-up level reads the SMP voice meters through it ([piano-keyup-release-swell](../docs/research/piano-keyup-release-swell.md) s7); other readers exist (rotor phase, `arm-part-activation.md`). Values taken from a stubbed read were recorded as constants.

## Higher Goal
LLE runs that behave as the instrument where the ARM reads DSP state.

## Acceptance Criteria
- [ ] A read returns the DSP's data memory word in the LLE
- [ ] The piano key-up of the LLE follows the meters
- [ ] Other findings that relied on a stubbed read are rechecked

## Out of Scope
The engine key-up (done in D1912).
