---
# ns4-a701
title: 'A:52 exact LLE: find why the SMP chip output does not carry the note (OQ50)'
status: completed
type: task
priority: normal
created_at: 2026-11-29T06:03:56Z
updated_at: 2026-11-29T07:39:10Z
parent: ns4-lle1
blocked_by:
    - ns4-gqyu
---



## Context

With the library bound (ns4-gqyu, PR #746) a Clavinet note reaches voice start and the ARM sends 67 messages, all to the SMP chip (comm 4), none to PNO ([a52-library-bind](docs/research/a52-library-bind.md) s4). The exact render of A:52 is still digital silence; SMP output first differs from 0 at tick 4345, before the first note. The Python flow runs the key event, voice frame, voice start and level method twice, the Rust boot once.

## Higher Goal

A non-silent exact render of a piano program, so fast-versus-exact can be scored (Phase 8, ns4-lle1).

## Acceptance Criteria

- [x] Trace what the SMP chip does with the voice record at `0x92856` (reads, stream, output) after the note-on
- [x] Test a second `select(core, id, 1)` and record binding state and key-event / voice-frame / voice-start counts
- [x] Re-run with the timer latency constants of PR #752 (START 1, STOP 2) and record whether SMP output changes
- [x] Say whether the assumed DSP-ready hooks (`GpioReady`, `StatusReady`) change the SMP result
- [x] Result recorded in `docs/research/a52-library-bind.md`, OQ50 updated and still open for the unresolved audio cause

## Out of Scope

- The firmware's own trigger of select (ns4 bean for OQ49).
- A model of the unit's storage.

## Summary of Changes

- Added optional second-library selection, DSP-ready hook suppression, SMP voice tracing, and probe arguments for reproducing the investigations.
- SMP trace read descriptor `0x92856` 27 times and walked descriptor records; the run read 14,592 sample words from bank 3, but host audio remained silent.
- A second `select(core,id,1)` replaced `[core+4]`, left `[core+8]` zero, and produced no second key event/frame/start. PR #752 timer constants left digests and output onset unchanged. Removing assumed ready hooks prevented descriptor placement; enabling them allowed voice/sample activity but did not make audio.
- Documented evidence and the remaining OQ50 question in `docs/research/a52-library-bind.md` and `docs/OPEN-QUESTIONS.md`. Targeted unit tests passed for select behavior and CLI argument parsing; `cargo fmt --all` ran.
