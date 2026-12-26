---
# ns4-lsfw
title: 'Firmware Leslie: check the recall words of the 24 rotary programs'
status: completed
type: task
priority: normal
created_at: 2026-12-23T05:30:00Z
updated_at: 2026-12-23T06:00:00Z
---

## Context
The opt-in firmware Leslie (`--leslie firmware`) computes its speed words and sends natively. They had not been compared with what the ARM writes for the factory programs.

## Higher Goal
The native firmware paths match the firmware, with the ARM and the LLE as oracle.

## Acceptance Criteria
- [x] ARM recall of the 24 factory programs with Organ on and the rotary on captured and compared ([leslie-program-recall](../../docs/research/leslie-program-recall.md)).
- [x] Any mismatch fixed in the opt-in path with a test; defaults unchanged.
- [x] Vox key queue order re-run on the ARM (`tools/arm_vox_queue.py verify`: 127 of 127).

## Out of Scope
Flipping `--leslie firmware`, `--leslie-drive` or `--vox-key-queue`; the ring DMA history; hardware checks.

## Summary of Changes
The horn follower word now follows the ARM's law (it was 2 or 3 units low at the fast speeds). `tools/arm_leslie_recall.py` reads the words from the captures.
