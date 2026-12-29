---
# ns4-fg09
title: 'Organ: the program''s SUSTPED bit is not decoded'
status: in-progress
type: bug
priority: normal
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
[Note](../docs/research/file-feature-gaps.md): 11 factory programs store it on a sounding organ layer (18 stored layers). The bit position is derived from field order and not verified.

## Higher Goal
The sustain pedal holds organ notes when the program says so.

## Acceptance Criteria
- [ ] Bit position verified on the firmware
- [ ] Decoded, applied, exported, with tests

## Out of Scope
Synth and Piano sustain.

## Summary of Changes
Decoded `Edt_Org_kSustainEnable` (`sustain_enable_a` at organ bit `160`, `sustain_enable_b` at `408`) in `OrganPresetDecoded` with lossless `pack`/`unpack` round-tripping and synthetic unit tests, tagged `ASSUMED` from `docs/research/arm-edit-params.csv` row 231. Not yet applied to default `Stage4Engine` `sustped` or verified against the firmware image because `.reference/` and `target/fw_unpacked/` are absent in this worktree (no D22 guard run possible here).

## Triage 2026-12-29

State at main `48c07c6b`: partial. Verify the sustain pedal bit (decoded as ASSUMED), apply and export it.
