---
# ns4-lp7k
title: Stage unison lane phases and the cutoff note follow-ups
status: completed
type: task
priority: normal
created_at: 2026-12-26T04:00:00Z
updated_at: 2026-12-26T04:00:00Z
---

## Context

[synth-fw-cutoff-clips](../docs/research/synth-fw-cutoff-clips.md) listed four open port items.

## Higher Goal

The native core matches the firmware (LLE as oracle).

## Acceptance Criteria

- [x] 5th Poly Arp: the differing stage found and ported under `--synth-stage-unison`
- [x] Filter Bank Ld, 80s Sci-Fi: compared per stage against the LLE
- [x] Ladder24 above 10 kHz: cause located
- [x] Default renders unchanged

## Out of Scope

Default changes. The ladder at the stage rate.

## Summary of Changes

`synth/lane_phases.rs` and the lane words in `synth/p_start_phases.rs`. Findings in [synth-lane-phases](../docs/research/synth-lane-phases.md). Ladder24 above 10 kHz stays open there.
