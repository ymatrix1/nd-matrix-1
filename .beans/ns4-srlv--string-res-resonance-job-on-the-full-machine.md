---
# ns4-srlv
title: 'String Res resonance job on the full machine'
status: completed
type: research
priority: normal
created_at: 2026-12-27T00:00:00Z
updated_at: 2026-12-27T00:00:00Z
---

## Context
Census row `piano.string_res` (223 programs). The ARM law of the resonance voices was ported opt-in from the unicorn harness with a made-up DSP level.

## Higher Goal
Every default behaviour is backed by the firmware or says why not.

## Acceptance Criteria
- [x] Run the job on the full machine with the sample DSP answering
- [x] Record what decides whether voices are added
- [ ] Trace the order of the walked voice list (needed before a port or a default)

## Out of Scope
Engine changes (`piano.rs` is in open pull requests).

## Summary of Changes
`--live-return` fetches the SMP level ring from the start; `--level-word` on `tools/arm_piano_resonance_voices.py`; `docs/research/piano-resonance-voices.md` s7.
