---
# ns4-sgbd
title: Signature sound bank demos against core and LLE
status: completed
type: task
priority: normal
created_at: 2026-12-24T00:00:00Z
updated_at: 2026-12-24T00:00:00Z
---


## Context
Nord publishes Stage 4 signature sound banks (programs) with demo audio. A demo played with a known program is a hardware reference the repository did not have for most synth programs. The owner approved downloading the banks and demos on 2026-12-24.

## Higher Goal
Find where the emulator differs from the instrument, separated into port gaps (core against LLE) and gaps neither model covers (LLE against recording).

## Acceptance Criteria
- [x] Notes estimated per demo and checked against renders; only agreeing windows measured
- [x] Core (default and candidate switches) and LLE rendered from the same notes and program
- [x] Per demo confidence and LLE limits recorded
- [x] `docs/research/signature-bank-demos.md` with numbers only; no vendor audio, programs or transcriptions committed

## Out of Scope
Tuning constants to the recordings; default flips; level and velocity validation.

## Summary of Changes
- `tools/demo_notes.py`, `tools/demo_metrics.py`, `tools/demo_compare.py` with unit tests.
- `docs/research/signature-bank-demos.md` and `docs/research/data/signature-bank-demos*` (config and tables).
- Review fixes: both channels are measured (not the mix), pitch trace and velocity tables are committed, two weak findings withdrawn.
- Ten simpler demos added (25 of 67), with a held note check of Env To Pitch.
