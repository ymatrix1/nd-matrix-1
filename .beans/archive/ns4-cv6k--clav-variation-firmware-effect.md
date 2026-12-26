---
# ns4-cv6k
title: Does the Clav variation change the sound?
status: completed
type: task
created_at: 2026-12-24T14:00:00Z
updated_at: 2026-12-24T14:00:00Z
parent: ns4-trkb
---

## Context
`piano.clav_variation` is decoded and unread; the feature gap census listed 6 factory programs with effect UNCONFIRMED.

## Higher Goal
Port the field if the firmware uses it, otherwise record that it does not.

## Acceptance Criteria
- [x] Firmware recall and note messages compared across the variation values (`tools/arm_clav_variation.py`)
- [x] Result recorded in `docs/research/piano-clav-variation.md`; census rule removed

## Out of Scope
OS versions other than v1.66; hardware recordings.

## Summary of Changes
No effect: identical ARM messages for every value. Nothing ported.
