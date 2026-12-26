---
# ns4-orsp
title: 'Run the LLE oracle faster (offline)'
status: completed
type: task
priority: normal
created_at: 2026-12-24T01:30:00Z
updated_at: 2026-12-24T13:00:00Z
parent: ns4-lle1
---

## Context
`lle_engine_run` is the audio oracle. It runs about 70 times slower than real time on a 4 vCPU
container (EMPIRICAL, one run, idle chips). Real time is not the goal here.

## Higher Goal
Shorter oracle runs with identical output.

## Acceptance Criteria
- [x] `--sharc-tier uop` starts with `--fx-routing firmware` (the tier wrapper forwards `set_unit_port`)
- [x] `--sharc-tier uop` translates only executed code (no `smc` on data tables), digest equal to `interp`
- [x] Time and digest of the `interp`, `uop`, `sb` and `sb-native` tiers measured on the same scenario
- [x] The fastest tier with an identical digest is what the oracle tools use
- [x] DSP passes of one tick can run on several threads with an identical digest (`--dsp-threads`, opt-in; [threaded-bus](../../docs/research/threaded-bus.md) s6)

## Out of Scope
Real time.

## Summary of Changes
- uop tier: on-demand code discovery. EMPIRICAL (OS v1.66, FX/PNO/ORG, 2400 ticks, fw routing, one note):
  `uop` 189.3 s to 2.83 s, `interp` 5.21 s, digest `e7c5fd4e4c23c65f` in all three.
- Tier matrix with sound (B3 factory programs, firmware routing, 3 rounds): `uop` 1.36x to 1.47x faster than `interp`, same digest in all runs; `sb` and `sb-native` no gain (`sb-native` runs native code on Windows x86_64 only). The oracle tools now pass `--sharc-tier uop` (`tools/lle_tiers.py`). [lle-oracle-speed](../../docs/research/lle-oracle-speed.md).
