---
# ns4-lph2
title: Native LP24 / HP24 amp runs an octave low on synth units
status: completed
type: bug
priority: normal
created_at: 2026-12-26T21:00:00Z
updated_at: 2026-12-28T12:00:00Z
---

## Context

Synth FX units run at `2F` (`docs/research/fx-unit-rates.md`). The native `fw_lp24` pair runs at `F` on every unit (D314). Found with the LLE at the firmware FX rate (`docs/research/lle-fx-defaults.md` s1.3).

## Higher Goal

Native synth `LP24` / `HP24` match the firmware.

## Acceptance Criteria

- [x] Synth unit stages use the `2F` corners, piano and organ stay at `F`
- [x] Crackle n Pd Whl amp within 1 dB of the LLE

## Out of Scope

Other amp types.

## Summary of Changes

Already delivered by [D1761](../../docs/decisions/D1761-synth-unit-lp24-hp24-at-twice-the-frame-rate.md) (`fx/fw_lp24_unit.rs`), which left this bean open. Checked on `main` at `7398e4a6`: synth units run at `2F`, piano and organ at `F` (test `a_synth_units_high_pass_sits_an_octave_above_a_piano_units`), and D1761 records the Crackle n Pd Whl amp at 0.0 dB level gap to the LLE ([amp-types-789](../../docs/research/amp-types-789.md) s11; not rerun now).
