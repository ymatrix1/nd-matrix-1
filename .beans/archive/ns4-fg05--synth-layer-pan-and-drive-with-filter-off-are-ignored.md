---
# ns4-fg05
title: 'Synth: stored layer pan (and Drive with the filter off) is ignored by default'
status: completed
type: bug
priority: normal
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-28T12:00:00Z
---

## Context
[Census](../docs/research/feature-gap-census.md): 35 programs store a non-zero synth layer pan; 1 stores Drive with the filter off. Both are ported behind `synth_layer_pan` and `synth_drive_filter_off`.

## Higher Goal
A loaded program has the stored stereo image.

## Acceptance Criteria
- [x] Layer pan on by default, with an opt-out. Drive with the filter off stays opt-in: D1595 names it as an ASSUMED part to keep opt-in
- [x] Before / after render on one panned program

## Out of Scope
Arp and Gate step pan.

## Summary of Changes
`synth_layer_pan` on by default (`--legacy-synth-layer-pan`). Width gap to the LLE on the 39 panned factory programs: dry median 6.1 to 1.8 dB, `PWM Pan Pad` -28.9 to -0.1 dB.

Not done on purpose: `synth_drive_filter_off` stays opt-in. Its curve with the filter off is ASSUMED, the LLE census moved away with it, and the owner's D1595 keeps it opt-in. One factory program stores it.
