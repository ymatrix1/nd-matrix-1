---
# ns4-atf2
title: 'Run the firmware reverb at the firmware call rate'
status: in-progress
type: bug
created_at: 2026-12-26T18:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
The native reverb tail is twice as long as the LLE with its FX cores at the firmware rate (`docs/research/absolute-level-tail-filter-vs-lle.md` s3).

## Higher Goal
Reverb pre-delay and tail as the firmware plays them (OQ21b).

## Acceptance Criteria
- [x] Synth reverb runs `0x120FDB` at twice the DSP frame rate, behind a switch (default on, D1725)
- [x] Piano reverb runs a port of `0x1211C1` (opt-in `--fx-reverb-piano-routine`)
- [ ] Impulse T60 and first echo against the LLE on every type (synth T60 on all 12 types done; piano cannot be judged on the current oracle; first echo not measured)
- [x] 384 program sweep before and after (reverb-call-rate.md section 5)

## Out of Scope
- A default change without the sweep and a decision

## Summary of Changes

See [reverb-call-rate](../docs/research/reverb-call-rate.md) and D1725. Left: a piano oracle (`ns4-fsp1`), then judge the piano routine.

## Triage 2026-12-29

State at main `48c07c6b`: partial. First echo not measured; piano routine still opt-in (ns4-fsp1 no longer blocks).
