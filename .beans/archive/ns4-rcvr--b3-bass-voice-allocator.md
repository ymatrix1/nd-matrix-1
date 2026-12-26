---
# ns4-rcvr
title: 'B3 Bass: voice allocator and key-up records, drive the stage'
status: completed
type: task
priority: normal
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context
The opt-in Bass stage drove the record 0 drawbar items, which a real note-on does not call, and wrote nothing on key-up (organ-bass-real-path).

## Higher Goal
The opt-in Bass stage writes what the instrument's ARM writes.

## Acceptance Criteria
- [x] Voice allocator and release records decoded
- [x] Python model equal to the ARM, write for write and voice for voice
- [x] Rust port drives the stage from the captured tables, v1.66 and v1.68
- [x] Default audio unchanged

## Out of Scope
Tonewheel leakage routine, output level of the clips, default flip.

## Summary of Changes
`organ/b3_bass_alloc.rs`, `b3_bass_tables.rs`, `b3_bass_partials.rs`, `b3_bass_layer.rs`; `tools/organ_bass_alloc.py`, `tools/arm_bass_alloc_oracle.py`; docs/research/organ-bass-allocator.md.
