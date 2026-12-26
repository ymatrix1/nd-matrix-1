---
# ns4-fmph
title: 'Synth: --synth-fm-unison copies start in phase'
status: completed
type: bug
priority: normal
created_at: 2026-12-24T13:30:00Z
updated_at: 2026-12-25T19:30:00Z
parent: ns4-lle1
---

## Context
FM Unison is mono by default; `--synth-fm-unison` read far wider than the LLE (`ns4-fsy1`, unison width).

## Higher Goal
Unison width of FM sounds as the firmware plays it.

## Acceptance Criteria
- [x] Copies start in phase, with a test
- [x] Width compared with the LLE on an edited voice and two factory programs

## Out of Scope
Making the switch a default.

## Summary of Changes
D1583, pull request 1583.
