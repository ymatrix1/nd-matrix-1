---
# ns4-fg05
title: 'Synth: stored layer pan (and Drive with the filter off) is ignored by default'
status: todo
type: bug
priority: normal
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
[Census](../docs/research/feature-gap-census.md): 35 programs store a non-zero synth layer pan; 1 stores Drive with the filter off. Both are ported behind `synth_layer_pan` and `synth_drive_filter_off`.

## Higher Goal
A loaded program has the stored stereo image.

## Acceptance Criteria
- [ ] Both default on, with opt-out flags
- [ ] Before / after render on one panned program

## Out of Scope
Arp and Gate step pan.

## Summary of Changes
None yet.

## Triage 2026-12-29

State at main `48c07c6b`: open PR #1984. Layer pan default. Drive with the filter off stays opt-in (D1595).
