---
# ns4-flic
title: 'Integration check of the defaults changed since 2026-12-24'
status: completed
type: task
priority: high
created_at: 2026-12-26T06:00:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-4qrk
---

## Context
Many defaults changed since 2026-12-24.

## Higher Goal
Nothing clips or goes silent by surprise, and a flip matches the LLE.

## Acceptance Criteria
- [x] Program sweep and click stress over the 384 factory programs
- [x] LLE comparison of the biggest movers
- [x] Run again after the five synth switches (pull request 1595) merge

## Out of Scope
Reverting defaults, tuning constants.

## Summary of Changes
`docs/research/flip-integration-check-2026-12-26.md`.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Actionable now.** PR #1595 merged on 2026-12-27 (D1595); rerun the integration check on current `main` (box 3). No rerun is recorded at `d6517707`.

2026-12-28 rerun on `7398e4a6`: `docs/research/flip-integration-check-2026-12-28.md`. Findings: `ns4-stv2`, `ns4-pcx7`, `ns4-fdr4`, `ns4-scu5`.

## Triage 2026-12-29

State at main `48c07c6b`: open PR #1999. Integration check rerun; follow-ups stv2, pcx7, fdr4, scu5.
