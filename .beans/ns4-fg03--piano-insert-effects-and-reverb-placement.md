---
# ns4-fg03
title: 'Piano FX: insert level and reverb routine differ from the firmware by default'
status: todo
type: task
priority: high
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-30T18:00:00Z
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

`piano_fx1_front` stays off: the owner asked to investigate the wah first, and D2026 is not met (placement EMPIRICAL, no `render_hash`, sweep or clip guard run, `Stereo Wah Clav` colour and `Snappy D6` level worse on a source that differs by 10 dB, OQ95). `reverb_piano_routine` not looked at.

## Triage 2026-12-29

State at main `48c07c6b`: partial. D1621 envelope wah question still open.
