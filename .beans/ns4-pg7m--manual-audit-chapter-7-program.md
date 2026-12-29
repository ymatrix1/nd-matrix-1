---
# ns4-pg7m
title: 'Manual audit, chapter 7 Program: morph copy, external clock, tests'
status: in-progress
type: task
priority: normal
created_at: 2026-12-27T12:00:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-mnga
---

## Context

The manual audit (`docs/manual-features.tsv`, rows M38-* to M45-*, pages 38-45) left chapter 7 with 34 missing, 104 partial and 20 untested rows. Several were already delivered by later PRs (layer copy, paste and swap; Aux KB LEDs; drawbar ladders).

## Higher Goal

Close the manual audit gaps (epic `ns4-mnga`).

## Acceptance Criteria

- [x] Morph Copy and Paste from a source pill (M39-24, M43-19)
- [x] Escape leaves morph assign when no overlay is open (M39-23)
- [x] The clock reads `EXT` while following an external MIDI clock (M40-09)
- [x] Tests for morph destinations, Layer Scene content, organ preset loads and overlay cancel
- [x] Stale rows updated with test citations
- [ ] Every remaining chapter 7 row closed

## Out of Scope

- Synth chapter, sample velocity timbre, loose preset files, MIDI pages 54-56.
- Per-program storage of Aux KB, Extern and output settings (chapter 11).

## Summary of Changes

- `modern_ui/shell/morph_clipboard.rs`: right-click Copy morph and Paste morph (standalone).
- `modern_ui/shell/top_bar/controls.rs`: `EXT` label.
- `modern_ui/shortcuts.rs`: Escape leaves morph assign.
- Rows: 17 newly `tested`, 5 notes updated (`docs/manual-features.tsv`).

## Remaining rows

| Rows | Why not in this change |
|---|---|
| M38-09, M38-10, M39-01, M38-06, M39-22, M39-25, M39-26, M39-30 | Morph assignment from the knobs and faders: touches every bay, which PR #1833 is rewriting. The largest gap; do it next, after #1833 merges |
| M39-03, M39-04, M39-12, M39-27, M39-28 | Drawbar, rotary and arp rate morphs are not played by the engine: need the firmware law first |
| M39-34, M39-35, M39-38 to M39-42, M39-46 | Keyboard Split page (split points, SET KEY, xFade): one screen, its own change |
| M39-48, M39-51, M40-03, M40-05, M40-08, M40-10, M40-12, M40-13 | Master Clock page and keyboard sync selection; sync defaults need firmware validation |
| M40-17, M40-18 | Transpose on/off has to cancel the program's stored transpose too, across program loads |
| M40-06, M40-24, M40-25, M40-30, M40-31, M40-34, M40-35, M41-01, M41-03, M41-05, M42-10 to M42-15, M41-24 | Store to bank locations and preset store: no location model in the app yet |
| M40-27, M40-28 | Memory Protect defaults to on in the menu; making Save obey it changes default behaviour |
| M40-04, M40-33, M41-07 to M41-09, M41-28, M41-30 | Untested mouse gestures of the BPM field, Save window and browser: need UI-level tests |
| M41-02, M41-04, M41-11 to M41-18, M41-29, M41-31, M42-01 to M42-09 | Browser modes (Abc, Cat, pages, Cancel, single layer load): the browser is in PR #1833 |
| M41-19 to M41-22 | MIDI and Extern LEDs are not drawn: top bar space, in PR #1833 |
| M41-26, M43-15 | Single layer preset load from the app |
| M42-16 to M42-23, M42-25 | Prog View modes and preset names |
| M42-24, M42-26, M42-28 to M42-33, M42-35, M42-37, M42-38 | Solo per layer and Undo coverage: FX and program edits bypass the engine undo |
| M43-01 to M43-04, M43-07, M43-09 | Section Edit and Layer Init All controls |
| M43-16, M43-18, M43-20 to M43-22 | Monitor mode, effect unit and program copy |
| M44-04, M44-09, M44-12 | Aux LEDs for Piano and Synth; Shift layer (bays are in PR #1833) |
| M44-08 | No test of the swell pedal on an external organ yet |
| M44-13 to M44-27 | Live Mode, program buttons and Num Pad: need the eight program buttons |
| M38-01, M38-04, M44-03, M45-11 | Program file storage of settings: with chapter 11 and bean `ns4-fg14` |
| M45-01 to M45-07 | Organize mode: library operations exist, the app has no screen for them |

## Triage 2026-12-29

State at main `48c07c6b`: partial. M38 to M45 rows: morph assign, Split page, Store locations, Live, Organize.
