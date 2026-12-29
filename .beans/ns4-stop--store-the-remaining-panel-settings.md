---
# ns4-stop
title: Store SUSTPED, PSTICK, KB Hold, GLOBAL flags, Aux KB and Extern settings
status: todo
type: task
priority: normal
created_at: 2026-12-27T12:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
`ProgramState::export_into` keeps the stored bits of these settings; a panel change to them is not stored. The bit positions are read today (`cbin/program_perf.rs`, `program_flags.rs`, `synth_sustain.rs`). `ProgramState` does not hold SUSTPED, and the engine loads most of these only under opt-in switches, so writing them needs the load side first.

## Higher Goal
Store keeps every setting of the program.

## Acceptance Criteria
- [ ] Each setting round-trips through Store, unedited bits identical

## Out of Scope
Synth sound fields of `LOSSY_FIELDS`.

## Triage 2026-12-29

State at main `48c07c6b`: open PR #1978. Panel switches stored (stacked on #1974 and #1967).
