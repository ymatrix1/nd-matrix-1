---
# ns4-cl4v
title: 'Piano: Clav TIMBRE (7 pickup EQ combinations) in the engine'
status: completed
type: task
priority: normal
created_at: 2026-12-21T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context
Manual p.26: Clav TIMBRE is the 7 combinations of the Soft, Treble and Brilliant rockers. The engine has no Clav timbre: `PianoTimbre` (`piano.rs`) is Off/Soft/Mid/Bright/Dyno1/Dyno2 and `piano/timbre_gain.rs::raw_of` collapses the Clav masks 6 and 7 to Bright. The GUI stores the rocker bits as UI only. See [manual-v16x-crosscheck](../../docs/research/manual-v16x-crosscheck.md) D1, OQ74.

## Higher Goal
Clav and Harpsichord programs with a stored Timbre sound like the instrument.

## Acceptance Criteria
- [x] Decide the source of the curves (firmware Clav class modes below `0x10`, or measured) and record it in OQ74
- [x] Engine type for the 7 combinations, mapped to the stored `kEq` value, default (no Timbre) bit-identical
- [x] Tests: each combination changes the spectrum as named, default render unchanged
- [x] Constants tagged VERIFIED / EMPIRICAL / ASSUMED; `docs/specs/piano-engine.md` s4 updated

## Out of Scope
Acoustic and Electric Timbre curves.

2026-12-23: #1119 traced the eight Clav modes ([piano-timbre-gain](../../docs/research/piano-timbre-gain.md) s2.1): they change no note-on word and can only act through request `0xC00B29E8` or the sound chips. The consumer was found the same day (see the summary below).

## Summary of Changes
2026-12-23 (D1259b): the curves are the firmware filter rows of modes below `0x10`, ported opt-in (`piano/timbre_filter/`, `PianoLayer::timbre_rocker`, `--firmware-piano-timbre` with `NS4_WAVE_TABLES`). Open (OQ74): which rocker combination is which `kEq` value, so "as named" is not checked and the GUI rocker switches are not wired.

Later on 2026-12-23: the rocker order is answered from the panel LEDs ([piano-timbre-gain](../../docs/research/piano-timbre-gain.md) s9): `kEq` bits 0, 1, 2 are Soft, Treble, Brilliant. Tests check the committed response of each rocker; default renders are unchanged. Not done here: the GUI rocker switches, an audio comparison, section 0 (OQ74).
