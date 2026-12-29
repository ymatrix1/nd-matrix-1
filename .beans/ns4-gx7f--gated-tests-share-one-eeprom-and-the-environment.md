---
# ns4-gx7f
title: 'Gated LLE tests expect different programs in one arm/eeprom.bin'
status: todo
type: bug
priority: normal
created_at: 2026-12-29T02:00:00Z
updated_at: 2026-12-29T02:00:00Z
parent: ns4-4qrk
---

## Context
`docs/research/gated-tests-lle-2026-12-29.md` s2: one image directory cannot satisfy all tests, and `bridge_off_is_byte_identical_to_the_path_without_it` fails when `NS4_WAVE_TABLES` is set.

## Higher Goal
One full run with all data reports only real failures.

## Acceptance Criteria
- [ ] Each test names the EEPROM file it needs
- [ ] `bridge_off` does not depend on the caller's environment

## Out of Scope
Committing any image or program.

## Summary of Changes

Not started.
