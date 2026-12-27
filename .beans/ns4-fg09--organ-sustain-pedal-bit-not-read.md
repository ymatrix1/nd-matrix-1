---
# ns4-fg09
title: 'Organ: the program''s SUSTPED bit is not decoded'
status: todo
type: bug
priority: normal
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-27T04:00:00Z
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
None yet.
