---
# ns4-sy5d
title: Make the approved synth switches the default
status: completed
type: task
priority: high
created_at: 2026-12-26T02:00:00Z
updated_at: 2026-12-26T05:00:00Z
parent: ns4-lle1
---

## Context
`--synth-fw-fm`, `--synth-unison-sync`, `--synth-filter-drive`, `--synth-lfo-unipolar` and `--synth-stage3` were opt-in. The owner approved the flip on 2026-12-25 ([D1595](../docs/decisions/D1595-five-synth-switches-default.md)).

## Higher Goal
The default synth sounds closer to the hardware clips.

## Acceptance Criteria
- [x] fw-fm, filter-drive, lfo-unipolar and stage3 on by default with `--legacy-synth-*` opt-outs, covered by `--legacy-all`; `--synth-fw-cutoff` stays off
- [x] unison-sync kept opt-in, reason recorded (synth-lane-phases)
- [x] 384 program sweep before and after, per switch; opt-outs reproduce `main`
- [x] Specs, decision, research note and golden hashes updated
- [ ] Hardware levels of the programs that move (owner, not available here)

## Out of Scope
`--synth-fw-cutoff`, `--synth-fm-unison`, `--synth-fm-phases`; tuning any constant.

## Summary of Changes
Defaults and opt-outs in `render_opts*.rs` and `SynthLayer::new`; the GUI synth preset copies the four; tools and tests follow. Results: [synth-five-default-sweep](../docs/research/synth-five-default-sweep.md).
