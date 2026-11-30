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

Earlier runs used an EEPROM image that did not contain the A:52 program and bound the `.npno` before firmware setup finished. Rebuilding the EEPROM from the factory image with the A:52 `.ns4p`, then binding after 900 ARM ticks, makes the firmware write a real SMP voice descriptor. The firmware later clears six SMP post-stage gates; reopening them diagnostically before the first note carries one voice through FX1 and the host. Later notes and piano layer B remain open follow-ups. See `docs/research/a52-end-to-end.md` section 8.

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
- [x] Identify the stale program EEPROM, early bind, and SMP gate reset as causes of the silent full render
- [x] Produce an A:52 piano voice and trace nonzero SMP output through FX1 and the host

## Out of Scope

- The firmware's own trigger of select (ns4 bean for OQ49).
- A model of the unit's storage.

## Summary of Changes

- Added optional second-library selection, DSP-ready hook suppression, SMP voice tracing, and probe arguments for reproducing the investigations.
- SMP trace read descriptor `0x92856` 27 times and walked descriptor records; the run read 14,592 sample words from bank 3, but host audio remained silent.
- A second `select(core,id,1)` replaced `[core+4]`, left `[core+8]` zero, and produced no second key event/frame/start. PR #752 timer constants left digests and output onset unchanged. Removing assumed ready hooks prevented descriptor placement; enabling them allowed voice/sample activity but did not make audio.
- Added a separate SMP-to-FX1 SPORT3B receive route with unit coverage. Isolated A:52 reruns remain silent even when the six post-stage words are forced to 1.0; the previously attributed nonzero output came from PNO1 signal in the recorded boot log, not the Clavinet SMP output.
- Corrected `docs/research/a52-library-bind.md`, `docs/research/a52-end-to-end.md`, and OQ50. A real A:52 voice now reaches SMP and FX1 with the diagnostic gate reopen; normal gate setup and later voices remain open.
- Identified the four gate-clear callsites inside the ARM state dispatcher and their caller.
- Historical: the earlier exact-engine reproduction used the wrong EEPROM and a pre-setup bind, so it did not enter the piano voice path. Section 8 records the corrected, still-partial result.
- Updated OQ50 and A:52 research docs; left firmware-native gate setup, subsequent voices, and OQ49 program selection open.
- Rebuilt the test EEPROM with the factory A:52 `.ns4p`; post-setup binding at tick 900 creates an SMP descriptor and places a sample page. Firmware later clears six SMP post-stage gates, so a diagnostic reopen at tick 4,000 is required for notes at the program timeline to reach FX1. A 7,000-tick run produced nonzero SMP/FX1/host output; the matched full run is being repeated with the gate reopen. Added layer A/B selection and deferred binding controls.
