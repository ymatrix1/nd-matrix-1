---
# ns4-fg03
title: 'Piano FX: insert level and reverb routine differ from the firmware by default'
status: in-progress
type: task
priority: high
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-31T00:00:00Z
---

## Context
[Census](../docs/research/feature-gap-census.md): piano inserts hear about 9 dB under the firmware level (108 programs, D1621); piano reverb runs the shared routine (159, D1725).

## Higher Goal
Piano effects react as on the hardware.

## Acceptance Criteria
- [x] Envelope wah question of D1621 closed
- [ ] `piano_fx1_front` and `reverb_piano_routine` default on, or the reason recorded

## Out of Scope
Reverb dry/wet law (ns4-ubmo).

## Summary of Changes
Envelope wah closed ([wah-input-level](../docs/research/wah-input-level.md)): the LLE wah hears the `--piano-fx1-front` level; D1621's worse colour came from a half rate oracle. No port change. `tools/lle_wah_probe.py` added.

`piano_fx1_front` stays off: the owner asked to investigate the wah first, and D2026 is not met (placement EMPIRICAL, no `render_hash`, sweep or clip guard run, `Stereo Wah Clav` colour and `Snappy D6` level and colour worse on a source that differs by 10 dB, OQ95; `24 Frames J3` and `Fan Club Piano` colour slightly worse, not traced). `reverb_piano_routine` not looked at.

2027-01-01: `reverb_piano_routine` compared with the LLE and stays opt-in until the owner approves it ([D2149](../docs/decisions/D2149-piano-reverb-routine-stays-opt-in.md), [fx-reverb-piano-lle](../docs/research/fx-reverb-piano-lle.md)). `piano_fx1_front` is unchanged.

Left (stopped on the owner's request to save credits, 2026-12-30):
- Owner decision on `piano_fx1_front` (PR 2087 is a draft, so the main CI jobs have not run).
- Before a flip: D2026 conditions ([wah-input-level](../docs/research/wah-input-level.md)), among them `render_hash`, the 384 program sweep and the 17 clip guard.
- OQ95 Clavinet rocker row (the `Stereo Wah Clav` colour and `Snappy D6` level regressions).
- Level gaps left on `LoFi Piano` and `Distorted Whl II`; `Wah EP Ondre J` colour with the rocker filter bypassed.
- LLE numbers were measured on `b3fb51b0`, before the later piano changes on `main`.

## Triage 2026-12-29

State at main `48c07c6b`: partial. D1621 envelope wah question still open.
