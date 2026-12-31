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

## 2026-12-30
Cause partly found: the LLE takes a sample's level from the map gains of the `.nsmp4`, the engine from the stroke gain. With the map gains `Cute Orchestra` and `Hybrid Str Whl` move towards the LLE; `Vibra Band`, `Intense Score`, `Brass and Wind` and `Sunrise Mello` do not. The map law alone leaves sample programs about 6 dB above the LLE, so it is opt-in.


## Left (2026-12-30, work stopped here)

- Find the fixed attenuation of the sample path: with the map gains (opt-in `--sample-map-gain`, PR 2099) sample programs sit about 6 dB above the LLE.
- Explain `Vibra Band`, `Intense Score`, `Brass and Wind` and `Sunrise Mello`, which the layer pan still moves away from the LLE.
- Sample velocity below 100 parts from the LLE on two measured layers.
- The LLE picks the map gain by the sounding key; check whether the zone choice follows an octave shift too.
- Balance error of `FM Cloud Whl` (0.68 to 1.61 dB) and `Rudiments` (0.88 to 1.55 dB) with the pan on: not explained.
- `Vibra Band` layers A and C differ in image when rendered alone (width gap 1.3 and 2.5 dB).
- Owner decision: the layer pan default of PR 1984 (D1984), not covered by D2026.
