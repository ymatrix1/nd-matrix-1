---
# ns4-ampl
title: 'Amp envelope of the default render against the full machine'
status: completed
type: task
priority: normal
created_at: 2026-12-27T00:00:00Z
updated_at: 2026-12-27T00:00:00Z
---

## Context
Census row `synth.envelope.attack` (289 programs) calls the default amp envelope assumed. The owner asked for every such row to be validated against the firmware.

## Higher Goal
Every default behaviour is backed by the firmware or says why not.

## Acceptance Criteria
- [x] Amp attack, decay and release read from a full-machine run
- [x] Runnable check of the default engine against the readings
- [x] Result and progress table in `docs/research/`
- [ ] Census rule updated (waits for #1595 and #1769, which edit `tools/program_gap_synth.py`)

## Out of Scope
Filter envelope depth, sample and FM layers, hardware comparison.

## Summary of Changes
The default already matches; no behaviour change. `docs/research/synth-amp-env-lle.md`, `tools/synth_amp_env_lle.py`, one test in `fw_env_settled.rs`, a doc correction in `fw_adr_law.rs`, `docs/research/firmware-validation-progress.md`.
