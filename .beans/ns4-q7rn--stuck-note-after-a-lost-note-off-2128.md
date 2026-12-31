---
# ns4-q7rn
title: 'Stuck note after a lost Note Off (#2128)'
status: completed
type: bug
created_at: 2026-12-31T00:00:00Z
updated_at: 2026-12-31T00:00:00Z
---

## Context
Issue #2128: in the standalone app a note keeps sounding after a lost Note Off, and playing the key again does not stop it. The engine counted Note Ons per key.

## Higher Goal
A flaky MIDI link is cleared by playing the key again, as on the instrument.

## Acceptance Criteria
- [x] Failing test first, for organ, piano and synth.
- [x] Firmware behaviour measured on the ARM (`tools/arm_note_restrike.py`).
- [x] One Note Off releases a key struck again.
- [x] Sustain, All Notes Off and transpose cases covered.

## Out of Scope
LLE and hardware runs; the plugin's `MultitimbralPerLayer` direct route (a release there already ends every voice of the key).

## Summary of Changes
A Note On for a held key is dropped; hold counts became flags. `docs/research/repeated-note-on.md`, D2143.
