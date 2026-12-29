---
# ns4-mn11
title: 'Manual audit: chapter 11 Menus (p.57-64)'
status: in-progress
type: task
priority: normal
created_at: 2026-12-27T12:00:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-mnga
---

## Context
Rows M57-* to M64-* of `docs/manual-features.tsv`. Many were stale: MIDI output and the app's Extern dials landed after the matrix was written.

## Higher Goal
Every behaviour of the manual works and has a test (ns4-mnga).

## Acceptance Criteria
- [x] Stale rows cite the tests that now exist (MIDI output, Extern menu and dials, pedal bars)
- [x] Reset All Settings leaves the settings stored with the program (M57-11)
- [x] Memory Protect greys out the Save window and browser overwrite and delete in the standalone app, with a tooltip and a dialog that leads to Settings > System (M57-05; D1880 proposed, owner confirms)
- [x] The bus card says it is inactive in Global routing mode (M59-08)
- [x] Tests for the right pedal rotor functions (M60-16) and the Device MIDI switches (M64-01..05)
- [ ] Settings stored with the program are written to and read from program files (M57-04, M58-02, M58-14, M59-03, M63-01, M63-09): positions not verified (OQ108)
- [ ] Remaining rows below

Remaining rows:

| Rows | Why open |
|---|---|
| M57-04, M58-02, M58-14, M59-03, M63-01, M63-09 | program file positions unverified (OQ108) |
| M58-13 | Aux KB is one app-wide setting until OQ108 |
| M57-06 | the app has no Live memory to edit |
| M57-12 | no instrument OS or hardware version to show |
| M58-01 | Program Levels is an output offset, not a change of the layer levels; needs a comparison |
| M59-05, M59-07, M59-09, M59-10, M59-12, M59-13 | standalone renders outputs 1-2 only (second stereo port); no separate Rotary arrow entry |
| M59-06 | mono-adapted piano and effects: the manual does not say how |
| M59-14, M60-15, M61-07, M62-13 | overview pages and per-type row hiding in Settings |
| M59-15 | physical output number per bus not drawn |
| M60-01, M60-05, M61-01, M61-04 | pedal type calibration; research in PR 1844 |
| M60-02, M60-11 | no control pedal percentage; bars are always three |
| M60-10 | SP-1 default would end MIDI half pedaling |
| M60-13 | pedal noise not gated by switch pedal types |
| M60-18 | following all lit panel functions is opt-in (no hardware run) |
| M61-03, M61-05, M61-06 | no standalone input for the rotor pedal and foot switch jacks |
| M62-04 | no arrow value on Layer B/C channels (Sect On only) |
| M62-06, M62-07, M62-10 | NRPN map, panel CC send and preset Program Change belong to the MIDI chapter |
| M64-07 | swell and volume are never sent together |
| M64-09..12, M64-15, M64-16 | Sound Manager features: online downloads and device restore are not available |
| M64-13 | device USB communication, out of scope |

## Out of Scope
Device USB communication (M64-13), MIDI chapter p.54-56, synth chapter, hardware rows.

## Summary of Changes
- `menus::stored_per_program`; Reset All skips those items.
- Memory Protect gate with tooltip and dialog (`overlays/memory_protect.rs`), standalone only.
- "BUSES INACTIVE" on the bus card in Global mode.
- Matrix rows of pages 57-64 refreshed; OQ108 added.

## Triage 2026-12-29

State at main `48c07c6b`: open PR #1974. #1974, #1967, #1978 cover program file storage; Program Levels offset and other rows remain.
