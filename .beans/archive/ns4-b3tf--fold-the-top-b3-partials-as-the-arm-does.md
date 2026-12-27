---
# ns4-b3tf
title: 'Organ: fold the top B3 partials as the ARM does'
status: completed
type: bug
created_at: 2026-12-27T12:00:00Z
updated_at: 2026-12-27T12:00:00Z
---

## Context
The VERIFIED re-check ([verified-recheck-synth-organ-piano](../../docs/research/verified-recheck-synth-organ-piano.md)) found two B3 rules that the v1.66 firmware contradicts. The fix sat on branch `fix/b3-fw-fold-and-perc` with no pull request.

## Higher Goal
The default B3 sound follows the firmware.

## Acceptance Criteria
- [x] Both claims confirmed on the v1.66 ARM from current `main`
- [x] Fold at wheel 90 and fold the percussion word, default on
- [x] `--legacy-b3-top-fold` and `--legacy-all` restore the old output
- [x] Factory programs rendered before and after

## Out of Scope
The fitted `WHEEL_GAIN` of wheels 86, 87 and 89.

## Summary of Changes
Pull request #1883, decision [D1883](../../docs/decisions/D1883-b3-top-partials-fold-as-the-arm.md).
