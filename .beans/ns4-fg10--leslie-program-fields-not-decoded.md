---
# ns4-fg10
title: 'Organ: Leslie mic distance, stop preset, angles and stop mode are not decoded'
status: in-progress
type: task
priority: low
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T17:00:00Z
---

## Context
[Note](../docs/research/file-feature-gaps.md): factory programs with a non-default value: stop mode 9, angles 9, mic distance 4, stop preset 3.

## Higher Goal
The rotary starts as the program stores it.

## Acceptance Criteria
- [ ] Offsets verified on the firmware (stop mode `122`, fast `123` and stop preset `115..118` are; mic is EMPIRICAL, angles ASSUMED)
- [x] Decoded and passed to the engine, or recorded as unused

## Out of Scope
Rotary DSP fidelity.

## Summary of Changes
Decoded `rotary_rotor_angle` (`99..105`, 7b), `rotary_horn_angle` (`106..112`, 7b), `rotary_stop_preset` (`115..118`, 4b), `rotary_mic_distance` (`119`, 1b), and `rotary_stop_mode` (`122`, 1b) in `OrganPresetDecoded` with lossless `pack`/`unpack` round-tripping and synthetic unit tests, tagged `ASSUMED` from `docs/research/arm-edit-params.csv` rows 216, 217, 219, 220, and 223. Not yet passed to the default engine sound or verified against the firmware image because `.reference/` and `target/fw_unpacked/` are absent in this worktree.

## Triage 2026-12-29

State at main `48c07c6b`: partial. Verify the Leslie field offsets (ASSUMED), pass to the engine or record unused.

## Update 2026-12-29

[leslie-program-fields](../docs/research/leslie-program-fields.md): the ARM recalls the speed from bits `122` / `123`, not from `81..82`. `--leslie-program-fields on` (opt-in) passes speed, stop mode, mic distance and stop preset to the engine; the store writes both bits. Angles recorded as unused.
