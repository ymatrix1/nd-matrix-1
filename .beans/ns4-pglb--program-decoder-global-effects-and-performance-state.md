---
# ns4-pglb
title: Program decoder reads GLOBAL effects, KB Hold and pitch stick
status: completed
type: task
priority: normal
---

## Context

The feature-gap census could not count GLOBAL effects, the master compressor, pitch stick, KB Hold and KB zone because the program decoder did not read them.

## Higher Goal

The Rust core plays a factory program with the state the firmware restores for it.

## Acceptance Criteria

- [x] GLOBAL flags decoded, round-trip safe, checked by firmware recall.
- [x] KB Hold and pitch stick decoded, checked by firmware recall.
- [x] Factory program counts in the research notes.
- [x] Engine switches, off by default.
- [x] Master compressor: no program field exists (documented).
- [x] KB zone: already decoded and applied (D73), no change.

## Out of Scope

The layer-sender scale change under Reverb GLOBAL (OQ93); firmware KB Hold latching behaviour.

## Summary of Changes

`cbin/program_flags.rs`, `cbin/program_perf.rs`, `engine/program_globals.rs`, `engine/program_perf.rs`, `--program-fx-global`, `--program-performance`, `tools/arm_program_globals.py`, `tools/arm_program_perf.py`.
