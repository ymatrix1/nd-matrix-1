---
# ns4-t6qa
title: 'LLE: answer the ARM DSP read-back (0xC0066E64) from the DSP memory'
status: in-progress
type: task
priority: normal
created_at: 2026-12-27T15:30:00Z
updated_at: 2026-12-31T23:59:00Z
---

## Context
`nord-arm` and the unicorn harnesses answer the read channel `0xC0066E64` with 0. The piano key-up level reads the SMP voice meters through it ([piano-keyup-release-swell](../docs/research/piano-keyup-release-swell.md) s7); other readers exist (rotor phase, `arm-part-activation.md`). Values taken from a stubbed read were recorded as constants.

## Higher Goal
LLE runs that behave as the instrument where the ARM reads DSP state.

## Acceptance Criteria
- [ ] A read returns the DSP's data memory word in the LLE
- [x] The piano key-up of the LLE follows the meters (`--live-return`, on for census piano runs)
- [ ] Other findings that relied on a stubbed read are rechecked

## Out of Scope
The engine key-up (done in D1912).

## Summary of Changes
`--live-return` (D1493) already served the read; the census oracle now passes it on piano runs ([lle-live-return-piano-keyup](../docs/research/lle-live-return-piano-keyup.md)).

Open: criterion 1 holds only with `--live-return`, one tick late, no FX reads, not the `lle_engine_run` default. Criterion 3: piano and three organ renders rechecked; the rotor phase and the unicorn harness findings are not.

## Triage 2026-12-29

State at main `48c07c6b`: partial. DSP read back only with --live-return; rotor phase not rechecked.

## 2026-12-29: on by default, FX words

- `lle_engine_run` turns the layer on by default (`NS4_LLE_LIVE_RETURN=0` opts out) and FX reads resolve to their core ([lle-dsp-read-back-default](../docs/research/lle-dsp-read-back-default.md)).
- Criterion 1 stays unticked: one tick late, a new word reads 0 once, the library default is off. Criterion 3 stays: rotor phase not triggered.

## 2027-01-01: Leslie input level on a speed change

The speed setter reads the Leslie input peak follower (`DM 0xB2F1C/1D`) to ask whether the input is silent. On slow and fast changes the answered and stubbed read give the same messages and audio ([lle-rotor-read-back](../docs/research/lle-rotor-read-back.md)). Criterion 3 stays unticked: a Stop mode and the findings of the unicorn harnesses are not rechecked.
