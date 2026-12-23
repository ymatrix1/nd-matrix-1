---
# ns4-m2up
title: 'FX Mod 2: synth layers play the synth unit''s own words (opt-in)'
status: completed
type: task
priority: normal
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context
Every Mod 2 port held the piano unit's words; organ and synth layers used them too (ASSUMED).

## Higher Goal
The native core renders each layer with the words its own DSP unit holds.

## Acceptance Criteria
- [x] Organ and synth unit words read from the firmware and compared with the piano unit's
- [x] Synth layers can run their own words, default off
- [x] Port compared with the SHARC oracle
- [ ] Organ `SPIN` second channel gain (consumer not traced, OQ21a)

## Out of Scope
Default flip (no hardware recording).

## Summary of Changes
`fx/fw_mod2_unit.rs`, `CanonRate::between`, `--fx-mod2-unit-words`, `tools/fx_mod2_unit_port.py`, `docs/research/fx-mod2-unit-port.md`.
