---
# ns4-pn5a
title: 'Manual audit: close the Piano chapter gaps (pages 23-26)'
status: in-progress
type: task
priority: high
parent: ns4-mnga
created_at: 2026-12-27T12:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
Rows M23-* to M26-* of [manual-features.tsv](../docs/manual-features.tsv) (manual v1.6X, chapter 5 Piano).

## Higher Goal
Every Piano behaviour in the manual works and has a test (epic ns4-mnga).

## Acceptance Criteria
- [x] The three `missing` rows work and are tested: M24-03, M25-02, M26-06
- [x] The size letter is shown after the model name (M24-23)
- [x] `untested` rows that need no vendor sample have a test
- [ ] The rows below are closed

## Out of Scope
Default sound changes without a firmware or LLE check; the synth chapter; sample velocity timbre (ns4-vtbr); loose preset files (ns4-loos).

## Remaining rows

| Rows | Why still open |
|---|---|
| M23-03 | Morph assignment from the Modern UI is a cross-section feature (no sender of `ProgramEdit::MorphDepth`) |
| M23-04 | Hold-to-solo gesture on the power button; the S chip does the solo. PR 1909 works on solo |
| M23-10 | Focused layer is highlighted, not blinking: a look choice |
| M23-11 | FX focus following the layer buttons is in PR 1891 |
| M23-22 | Downloading and writing instrument memory: no device write path |
| M24-07, M24-08 | Per-size pedal-down ranges need the factory bank to test |
| M24-09, M25-14, M25-19 | Type gating exists behind `--piano-type-gating`; the default needs a firmware or LLE check |
| M24-12 | A Piano section preset store in the Modern UI (save dialog work, PR 1880 changes it) |
| M24-14 to M24-17 | What each Clav model records is vendor sample content; needs the user bank |
| M24-18, M24-20 | TYPE does not load a model of the type and there is no model stepper: the next UI PR |
| M24-21 | Type chip of layer B after a browser pick has no test; goes with M24-18 |
| M24-22 | No Prog View dependence |
| M25-01, M25-03, M25-04, M25-10 | No Shift + dial LIST or INFO view; the browser stands in |
| M25-08, M25-09, M25-12, M25-13, M25-15 | Firmware laws are opt-in; a default change needs validation per law |
| M25-21, M25-25 | No pedal-type or piano-type condition on pedal noise (PR 1763 changes pedal noise) |
| M26-16, M26-17, M26-26, M26-27 | Default timbre filters; the firmware filter is opt-in and needs the OS file |
| M26-28 | Neighbouring-key unison is opt-in (`--piano-unison-fw`) |
| M23-23, M26-01 | Hardware only |

## Summary of Changes
- Type chip of a missing piano flashes; browser list header `TYPE n/total`; `Sustain Only` in the Pedal menu.
- Size letter after the model name; `Misc` chip label; Dyno chips dimmed on non-electric types.
- The classic panel dial follows a model whose header name differs from its file name.
- Tests for M23-01, M23-12, M24-04, M24-13, M26-02, M26-21 to M26-24, M26-30.

## Handover
State: draft PR 1922 (branch `feat/piano-manual-audit`), ready for review. Rows still open are in the table above.

Next steps:
1. M24-18, M24-20, M24-21: TYPE loads a model of the type and a model stepper in the Piano bay.
2. M24-12, M25-01, M25-04, M25-10: Piano preset store and a LIST / INFO view, after PR 1880.
3. The missing-piano flash is not cleared by a preset Undo or by an Init that loads no program.

Commands: `python3 tools/check_manual_features.py`, `cargo test -p nord-gui --lib`, and the list in `AGENTS.md` ("Checks before pushing").

## Triage 2026-12-29

State at main `48c07c6b`: partial. M23 to M26 rows partial or untested.
