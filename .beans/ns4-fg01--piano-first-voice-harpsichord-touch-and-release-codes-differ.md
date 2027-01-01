---
# ns4-fg01
title: 'Piano: default voice start and release differ from the firmware (extra voice, harpsichord touch, release codes)'
status: todo
type: bug
priority: high
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-30T21:00:00Z
---

## Context
[Census](../docs/research/feature-gap-census.md): the extra first voice plays on 250 programs although the SMP mutes it; release time and shape codes, de-emphasis (header 0xB5, 280) and harpsichord touch (3) apply only behind opt-ins.

## Higher Goal
A default piano note starts and ends as on the hardware.

## Acceptance Criteria
- [ ] Each of `piano_extra_mute`, release codes, de-emphasis, harpsichord touch measured against the LLE
- [ ] Each one default on, or the reason recorded

## Out of Scope
Key-up after a long hold (ns4-m2rq), level slew (ns4-gf6r), String Res and pedal noise (ns4-pdnr).

## Summary of Changes
2026-12-29: release time and shape codes measured against the LLE on the piano-only programs ([piano-release-lle-2026-12](../docs/research/piano-release-lle-2026-12.md)); both stay opt-in until the D22 guard is run. Extra mute, de-emphasis and harpsichord touch not measured.

2026-12-30: the extra first voice is already muted by default (D1486); `--firmware-piano-extra-mute` renders as the default ([piano-held-level-lle](../docs/research/piano-held-level-lle.md)).

## Triage 2026-12-29

State at main `48c07c6b`: partial. De-emphasis write probe verified on the LLE (`tools/piano_deemphasis_lle.py`, SMP firmware `pc 0x1c05ea` writes section 0 for rows 0/1/2 to `0xB2073`/`0xB20C7` with no shortcuts on 6/6 programs). Stays opt-in (`--firmware-piano-deemphasis`) per D1547 and D2035 because D2026 conditions 1, 4, and 5 are not met (`Classic Wurly` with `kEq = 3` gets worse without `--firmware-piano-timbre`).
