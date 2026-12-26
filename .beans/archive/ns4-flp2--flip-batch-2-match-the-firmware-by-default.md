---
# ns4-flp2
title: 'Flip batch 2: the native default matches the firmware'
status: completed
type: task
priority: high
created_at: 2026-12-24T03:00:00Z
updated_at: 2026-12-24T05:00:00Z
---

## Context
Owner approvals of 2026-12-23 and 2026-12-24 to make the ported firmware behaviour the default, without the 17-clip guard.

## Higher Goal
The native core does what the firmware does.

## Acceptance Criteria
- [x] Four switches default on, each with a `--legacy-*` opt-out covered by `--legacy-all`
- [x] Layer Init, the GUI presets and the sweep tools keep the opt-outs
- [x] 384-program sweep against `main`, all opt-outs reproducing it
- [ ] 17 hardware clips (owner, local; docs/research/flips-to-validate.md)

## Out of Scope
Synth cutoff factor (owner, 2026-12-24), stage 3, oracle and coupled P rows, envelope laws, filter drive and gain, firmware cutoff, delay line levels, B3, Farfisa, Leslie, organ level chain.

## Summary of Changes
`render_opts_batch2.rs`: synth vibrato law, piano delay loop latency, Mod 2 unit words and frame rate. Switches with an `ASSUMED` or `EMPIRICAL` part, the compressor call rate and the cutoff factor stay opt-in (D1467).
