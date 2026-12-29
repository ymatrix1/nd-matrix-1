---
# ns4-mgst
title: 'Manual audit: close the Getting started chapter rows (p.11-18)'
status: in-progress
type: task
priority: high
created_at: 2026-12-27T14:00:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-mnga
---

## Context
Rows M11-* to M18-* of `docs/manual-features.tsv`. Several were stale (the Delay controls of PR 1813 had landed after the audit) or lacked a test; the layer SOLO monitor of p.15 was missing.

## Higher Goal
Every behaviour of manual chapter 3 works and has a test (bean ns4-mnga).

## Acceptance Criteria
- [x] Layer SOLO monitor in the app: M15-13, M15-14
- [x] Tests for Store, Escape, section ON, default split, Layer Scene II, Delay controls and Master Level rows
- [x] Stale rows updated with test citations
- [ ] Remaining rows below closed

## Out of Scope
Synth-only rows (M16-*, the arpeggiator rows of p.17): the Synth session. Rows other open PRs deliver.

## Remaining rows
| Rows | Why they stay |
|---|---|
| M14-11 | No per-layer FX focus indication (PR 1891 delivered M14-10 and M18-09) |
| M13-04, M13-05, M13-06 | Memory Protect and the System menu: PR 1880 |
| M12-10 | Section Edit is absent (Escape leaving morph assign came with PR 1890) |
| M15-21, M15-23, M15-24, M15-22, M18-03, M11-10 | Morph assignment by moving a control is not in the app; a feature of its own |
| M13-16 to M13-22 | Live Mode is disabled in the Modern UI (OQ66) |
| M11-03, M11-05, M11-06, M13-08 to M13-12 | Storing into bank locations, Program buttons and pages: a program-store feature of its own |
| M12-15 to M12-18 | Prog View modes exist only in the panel model |
| M12-02, M12-04, M12-05, M12-08, M12-09, M11-08 | Shift and hold gestures: the app uses chips and lists; needs a design decision |
| M15-02 to M15-06, M15-10 | No split edit screen and no Section Edit |
| M11-11 | Monitor function: needs the stored value of every control |
| M11-12, M18-08 | Level LED graphs on Piano and Synth, focused layer blink: the bay strips PR 1833 reworks |
| M12-20, M12-21, M14-18, M14-24, M14-25 | Preset Browser behaviour; `browser.rs` is changed by PRs 1833 and 1880 |
| M12-01, M12-14, M13-01, M13-02, M13-09, M14-19, M17-15, M17-16, M18-06 | Not reached in this PR (M13-02: several controls do not set the edited mark) |
| M16-*, M17-02 to M17-14, M17-19 | Synth-only: the Synth session |
| M12-03, M14-22, M15-12 | Partial: the cited test does not cover the whole row (see its note) |
| M17-24, M17-25 | No single test drives the four synced functions, or effect sync per section |

## Summary of Changes
- `Stage4Engine::set_layer_monitor` (`engine/layer_monitor.rs`) and the `SOLO` chip (`modern_ui/layer_solo.rs`).
- Tests in `modern_ui/getting_started_tests.rs`, `modern_ui/layer_solo.rs`, `audio/callback.rs`.
- 24 rows now tested.

## Triage 2026-12-29

State at main `48c07c6b`: partial. M11 to M18 rows partial, untested or missing.
