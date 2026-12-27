---
# ns4-fz7c
title: 'Fuzz the CBIN and sound file parsers'
status: completed
type: task
created_at: 2026-12-26T23:30:00Z
updated_at: 2026-12-26T23:30:00Z
parent: ns4-xc5n
---

## Context
The `CBIN`, `.ns4b`, `.nsmp4` and `.npno` parsers read user files and had no mutation testing.

## Higher Goal
A damaged or hostile file gives an error, never a crash or a huge allocation.

## Acceptance Criteria
- [x] Seeded mutation tests on synthetic fixtures, failing on panics and large allocations
- [x] Findings fixed, each with a regression test that fails without the fix
- [x] Long local run clean (`NS4_FUZZ_ITERS=1000000`)

## Out of Scope
- OS update containers (`.zip`, `.dmg`, firmware), SFZ, WAV and FLAC
- Coverage-guided fuzzing (`cargo-fuzz`)

## Summary of Changes
- `crates/nord-core/tests/parser_fuzz/`; fixes in `backup.rs`, `backup_writer.rs`, `piano_sample.rs`, `npno_level.rs`, `piano.rs`; `docs/specs/cbin-and-presets.md`.
