---
# ns4-slvl
title: 'Sample layers do not mix at the LLE levels in multi-layer programs'
status: todo
type: bug
priority: normal
created_at: 2026-12-29T15:00:00Z
updated_at: 2026-12-29T15:00:00Z
---

## Context
[synth-layer-pan](../docs/research/synth-layer-pan.md) s4.1: on `Cute Orchestra` layer C holds 6 % of the power on the LLE and 54 % natively; `Brass and Wind`, `Sunrise Mello`, `Vibra Band` (partly readable) differ too, and on `Intense Score` each layer's own left / right balance differs by 1.5 to 2.3 dB. With the layer pan on, this shows as a stereo balance or width gap.

## Higher Goal
Multi-layer sample programs mix their layers as the instrument does.

## Acceptance Criteria
- [ ] Cause found (sample level, velocity or envelope)
- [ ] Layer shares of the two programs within 3 dB of the LLE

## Out of Scope
The pan law.

## Summary of Changes
None yet.
