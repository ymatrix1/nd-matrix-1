---
# ns4-unw1
title: 'SHARC uop native tier: wire it, compare digest and time against uop'
status: completed
type: task
created_at: 2026-12-24T18:00:00Z
updated_at: 2026-12-24T19:00:00Z
parent: ns4-lle1
---

## Context
`Engine::UopNative` armed Tier 1 only: `arm_for` did not call `uop_native_install`.

## Higher Goal
Faster SHARC emulation with identical output.

## Acceptance Criteria
- [x] Wire the install as opt-in and compare digests on factory programs
- [x] Time it against `uop` over several runs
- [x] Keep it only if it is faster (it is not: reverted)

## Out of Scope
Default tier, arm64 (OQ53).

## Summary of Changes
Wired in `ffae2dd9`, reverted: digests equal, 1.27x to 1.59x slower. `docs/research/sharc-uop-native-wiring.md`.
