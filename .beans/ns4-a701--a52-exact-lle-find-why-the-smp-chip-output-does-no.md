---
# ns4-a701
title: 'A:52 exact LLE: find why the SMP chip output does not carry the note (OQ50)'
status: in-progress
type: task
priority: normal
created_at: 2026-11-29T06:03:56Z
updated_at: 2026-11-29T22:58:34Z
parent: ns4-lle1
blocked_by:
    - ns4-gqyu
---




## Context

Earlier helper-driven traces reached Clavinet voice start and saw 67 ARM messages to SMP (comm 4), none to PNO ([a52-library-bind](docs/research/a52-library-bind.md) s4). A current exact-engine reproduction with direct `.npno` binding and a MIDI note does not reach the key-object or voice-start path; this discrepancy is the focus of the remaining OQ50 work. The older Python flow runs the key event, voice frame, voice start and level method twice; the Rust boot once.

## Higher Goal

A non-silent exact render of a piano program, so fast-versus-exact can be scored (Phase 8, ns4-lle1).

## Acceptance Criteria

- [x] Trace what the SMP chip does with the voice record at `0x92856` (reads, stream, output) after the note-on
- [x] Test a second `select(core, id, 1)` and record binding state and key-event / voice-frame / voice-start counts
- [x] Re-run with the timer latency constants of PR #752 (START 1, STOP 2) and record whether SMP output changes
- [x] Say whether the assumed DSP-ready hooks (`GpioReady`, `StatusReady`) change the SMP result
- [x] Result recorded in `docs/research/a52-library-bind.md`, OQ50 updated and still open for the unresolved audio cause
- [x] Trace the gate writes and isolate the recorded boot-log signal from the A:52 SMP output
- [x] Trace the state-dispatch callers and states that clear the SMP post-stage words
- [x] Explain why the current exact-engine reproduction stays silent: program recall/layer application is not exercised, and no SMP voice-start record is written
- [ ] Produce a firmware-recalled A:52 piano voice and trace its nonzero SMP output through FX1

## Out of Scope

- The firmware's own trigger of select (ns4 bean for OQ49).
- A model of the unit's storage.

## Summary of Changes

- Added optional second-library selection, DSP-ready hook suppression, SMP voice tracing, and probe arguments for reproducing the investigations.
- SMP trace read descriptor `0x92856` 27 times and walked descriptor records; the run read 14,592 sample words from bank 3, but host audio remained silent.
- A second `select(core,id,1)` replaced `[core+4]`, left `[core+8]` zero, and produced no second key event/frame/start. PR #752 timer constants left digests and output onset unchanged. Removing assumed ready hooks prevented descriptor placement; enabling them allowed voice/sample activity but did not make audio.
- Added a separate SMP-to-FX1 SPORT3B receive route with unit coverage. Isolated A:52 reruns remain silent even when the six post-stage words are forced to 1.0; the previously attributed nonzero output came from PNO1 signal in the recorded boot log, not the Clavinet SMP output.
- Corrected `docs/research/a52-library-bind.md`, `docs/research/a52-end-to-end.md`, and OQ50. The gate-clear handlers are identified. The real firmware-recalled voice and SMP-to-FX signal remain open.
- Identified the four gate-clear callsites inside the ARM state dispatcher and their caller.
- The current exact-engine MIDI reproduction does not enter the piano key/voice-start path or write nonzero SMP step fields; the boot-log audio is PNO1 before the note. Direct `.npno` binding is not program recall.
- Updated OQ50 and A:52 research docs; left the end-to-end voice and audio criterion open pending firmware program-layer application (OQ49).
