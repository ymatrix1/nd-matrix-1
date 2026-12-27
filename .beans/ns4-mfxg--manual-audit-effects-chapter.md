---
# ns4-mfxg
title: 'Manual audit: close the Effects chapter rows (p.48-53)'
status: in-progress
type: task
priority: high
created_at: 2026-12-27T13:30:00Z
updated_at: 2026-12-27T13:30:00Z
parent: ns4-mnga
---

## Context
Rows M48-* to M53-* of `docs/manual-features.tsv`. Many were stale: the Modern UI controls of PRs 1813 and 1820 had landed after the audit.

## Higher Goal
Every behaviour of manual chapter 9 works and has a test (bean ns4-mnga).

## Acceptance Criteria
- [x] Layer buttons move the FX focus (M48-07)
- [x] LAYER FX OFF in the app (M48-20)
- [x] Drive LED (M51-21); synced Mod 1 Rate shows the clock division (M49-22)
- [x] Stale rows updated with test citations; missing tests added
- [ ] Remaining rows below closed

## Out of Scope
Synth chapter, MIDI chapter, a new skin or layout.

## Remaining rows
| Row | Status | Why it stays |
|---|---|---|
| M48-10 | partial | No separate yellow FX FOCUS LED; the FX chip is lit in the accent colour. A change of the bay strips, which PR 1833 is reworking |
| M48-13 | partial | In Group mode only the tab lights, not the FX chip of the section. Same files as PR 1833 |
| M49-16 | partial | A Rate morph does not move a PED wah. What the ARM does with a morphed PED wah was not run |
| M49-12 | partial | A Wah picked in the app runs the engine band-pass; the firmware low-pass runs only from a loaded program |
| M50-03, M51-23, M52-03, M52-14 | partial | The app cannot assign a morph to an FX parameter (`MorphTarget`) |
| M50-11 | untested | The 50 percent threshold lives inside the chorus firmware port; a test needs the second delay line observed on its own |
| M50-26 | partial | Delay TAP in Analog mode bends the repeats. The firmware behaviour of a delay tap was not run |
| M51-13 | partial | The filter difference of Analog mode is opt-in (`--fx-delay-analog`); making it default needs a firmware or LLE validation |
| M51-17 | partial | Swing ratio is open (OQ72) |
| M52-04 | partial | No morph assignment for the Amp Freq knob in the app (the morph UI is not an Effects concern alone) |
| M52-26 | missing | Compressor ACTIVE LED needs gain reduction telemetry, and what lights it is a guess from the panel figure |
| M53-11, M53-12 | missing | Rotary speed morph: the program field is not decoded and the engine has no such morph destination |
| M53-14 | missing | Close Mic in program files: the bit is not known |

## Summary of Changes
- `fx_focus::follow_layer` and `LayerKb::press_layer`; `fx_modes::layer_fx_off` on Shift + click of `Org`.
- Drive LED and synced Mod 1 Rate readout in the Effects bay.
- Tests in `bays/effects_tests/manual.rs`, `fx/tests_chain/manual.rs`, `organ/leslie_tests.rs`; 39 rows newly tested.
