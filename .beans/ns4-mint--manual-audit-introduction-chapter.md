---
# ns4-mint
title: 'Manual audit: close the Introduction chapter (p.2-8)'
status: in-progress
type: task
priority: normal
created_at: 2026-12-27T12:00:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-mnga
---

## Context
Chapter 1 of [manual-audit-2026-12-27](../docs/research/manual-audit-2026-12-27.md), rows `M02-*` to `M08-*`. The matrix is older than `main`: several rows were delivered by later PRs.

## Higher Goal
Every behaviour in the manual works and has a test.

## Acceptance Criteria
- [x] Piano and Synth layer faders have the LED ladder of manual p.7 (`M07-03`)
- [x] Stale rows carry a test citation (`M07-02`, `M07-07`, `M07-09`, `M07-10`)
- [x] Notes of `M03-01`, `M03-02`, `M08-01` say what `main` still lacks
- [ ] Every row of the chapter is `tested` or `hardware` (the rows below remain)

## Out of Scope
Sample Editor (`M03-03`). Synth display pages (synth chapter). Morph assignment (Program chapter).

## Summary of Changes
- `bays/layer_fader.rs`: level ladder on the Piano and Synth faders, from the level the engine plays.
- `engine/tests_manual_intro.rs`: a held note sustains through a program change.

Remaining rows:

| Row | Why |
|---|---|
| `M03-01` | Needs writing sounds into instrument memory or a backup; no open PR |
| `M03-02` | Needs sound add, remove and transfer in the manager; no open PR |
| `M03-03` | Sample Editor, out of scope |
| `M07-06` | Synth display pages and dials: synth chapter |
| `M07-11` | No widget assigns a morph depth; belongs to the Program chapter (PR #1890 adds copy and paste only) |
| `M08-01` | No restore of presets, samples or pianos; no open PR |

## Triage 2026-12-29

State at main `48c07c6b`: partial. M03-01/02, M07-06, M07-11, M08-01 partial; M03-03 missing.
