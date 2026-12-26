---
# ns4-fxpr
title: 'LLE: run the FX cores once per 2 frames'
status: completed
type: task
priority: high
created_at: 2026-12-22T21:00:00Z
updated_at: 2026-12-25T17:00:00Z
parent: ns4-lle1
---

## Context
`lle_engine_run` calls each FX unit once per 4 frames; the firmware calls it once per 2 ([fx-same-input](../../docs/research/fx-same-input.md) s6, [fx-unit-rates](../../docs/research/fx-unit-rates.md) s2). A piano unit skips half the signal and a synth unit runs at `F`, not `2F`. EMPIRICAL.

## Higher Goal
The oracle is right about the FX, so the native core can be measured against it.

## Acceptance Criteria
- [x] `tools/lle_fx_call_rate.py` reports one call per 2.00 frames (opt-in, D1520)
- [x] The input stage passes every frame to the FX cores (opt-in)
- [x] The full-sound and same-input censuses are rerun

## Out of Scope
Native effects and their defaults.

## Notes
2026-12-24: problem confirmed on `main` `c550ca82` (`lle_fx_call_rate.py`: one call per 4.00 frames). How the core reads the synth frames and what the opt-in needs: [fx-synth-input-rate](../../docs/research/fx-synth-input-rate.md). Implementation waits for #1454; it enters as an opt-in with the default digests unchanged.

## Summary of Changes
Opt-in `NS4_LLE_FX_FW_RATE=1` (D1520, #1520). Censuses of both rates: [fx-fw-rate-census](../../docs/research/fx-fw-rate-census.md). Default unchanged; making it the default waits for the regressions there.

2026-12-25 audit: all criteria met (#1520, D1520). Flipping the default is not in scope.
