---
# ns4-lph2
title: Native LP24 / HP24 amp runs an octave low on synth units
status: todo
type: bug
priority: normal
created_at: 2026-12-26T21:00:00Z
updated_at: 2026-12-26T21:00:00Z
---

## Context

Synth FX units run at `2F` (`docs/research/fx-unit-rates.md`). The native `fw_lp24` pair runs at `F` on every unit (D314). Found with the LLE at the firmware FX rate (`docs/research/lle-fx-defaults.md` s1.3).

## Higher Goal

Native synth `LP24` / `HP24` match the firmware.

## Acceptance Criteria

- [ ] Synth unit stages use the `2F` corners, piano and organ stay at `F`
- [ ] Crackle n Pd Whl amp within 1 dB of the LLE

## Out of Scope

Other amp types.
