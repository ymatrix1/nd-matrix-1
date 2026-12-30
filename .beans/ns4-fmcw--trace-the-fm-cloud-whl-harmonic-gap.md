---
# ns4-fmcw
title: 'Trace the FM Cloud Whl layer A harmonic gap against the LLE'
status: todo
type: bug
priority: normal
created_at: 2026-12-30T15:30:00Z
updated_at: 2026-12-30T15:30:00Z
---

## Context
h2-h1 is 23 dB above the LLE with Drive 0. Recorded only in `docs/research/census-synth-2026-12-29.md`, which also lists `J3 Soul Lead` and `12dB Sweep` (9 dB or more). Whether `--synth-osc-env-linear-attack` stays opt-in (`crates/nord-core/src/render_opts.rs`) is also open.

Found by a review of the cloud sessions before archiving them, at main `ed0aecf6f`.

## Higher Goal
Synth FM matches the firmware.

## Acceptance Criteria
- [ ] The cause is named, or fixed with a test
- [ ] `J3 Soul Lead` and `12dB Sweep` are traced or listed with a reason
- [ ] `--synth-osc-env-linear-attack` is settled

## Out of Scope
Anything not named above.

## Summary of Changes
None yet.
