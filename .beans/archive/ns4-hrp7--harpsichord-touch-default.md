---
# ns4-hrp7
title: 'Harpsichord touch: close the open firmware points and compare with the LLE'
status: completed
type: task
priority: normal
created_at: 2026-12-26T22:00:00Z
updated_at: 2026-12-26T23:30:00Z
---

## Context

D1496 kept `--firmware-piano-harpsichord-touch` opt-in for two unverified parts.

## Higher Goal

French Harpsi plays as the firmware plays it.

## Acceptance Criteria

- [x] Find what sets `P[0x44]` (`class == 7`)
- [x] Find whether the key-up level is shifted (it is not; the key-up record selector differs)
- [x] Explain the 0.73 correlation (fixed lag, 0.5 cent pitch offset)
- [x] Compare switch on and off with the LLE
- [x] Default with opt-out, sweep, decision D1757

## Out of Scope

A hardware recording; the 0.5 cent pitch offset.

## Summary of Changes

`npno_level/key_up.rs` harpsichord selector, `firmware_harpsichord_touch` default, [piano-harpsichord](../../docs/research/piano-harpsichord.md), PR #1757.
