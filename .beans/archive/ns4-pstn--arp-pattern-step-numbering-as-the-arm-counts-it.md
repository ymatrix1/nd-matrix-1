---
# ns4-pstn
title: Arp Pattern step numbering as the ARM counts it
status: completed
type: task
created_at: 2026-12-23T18:30:00Z
updated_at: 2026-12-23T18:50:00Z
parent: ns4-xc5n
---

## Context

[arp-step-law](../../docs/research/arp-step-law.md) left step numbering with a Pattern on unmeasured (audio-remaining row 19).

## Higher Goal

The arpeggiator walks its notes as the firmware does.

## Acceptance Criteria

- [x] Rests, ties, release with KB Sync off and the KB Sync restart run on the ARM harness.
- [x] The differences are ported under `--synth-arp-step-law`, default renders unchanged, with tests.

## Out of Scope

Master Clock on; a default flip.

## Summary of Changes

`synth/arp.rs`, `synth/arp_step_law.rs`, `synth/perf.rs::sync_reset`, `synth/tests_arp_pattern_steps.rs`, section 6 of the research note and the decision record.
