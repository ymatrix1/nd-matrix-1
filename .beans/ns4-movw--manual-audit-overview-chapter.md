---
# ns4-movw
title: 'Manual audit: close the Overview chapter (p.9-10)'
status: in-progress
type: task
priority: normal
created_at: 2026-12-27T17:00:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-mnga
---

## Context
Chapter 2 of [manual-audit-2026-12-27](../docs/research/manual-audit-2026-12-27.md), rows `M09-*` and `M10-*`. The rows summarize features of later chapters, and several were delivered by later PRs.

## Higher Goal
Every behaviour in the manual works and has a test.

## Acceptance Criteria
- [x] Filter slopes have response tests (`M10-12`, `M10-13`)
- [x] Effect rows carry a test (`M10-20` to `M10-25`)
- [x] `M10-17` to `M10-19` match what the Synth bay has now
- [ ] Every row of the chapter is `tested` (the rows below remain)

## Out of Scope
Synth features (synth chapter) and features of chapters with open PRs.

## Summary of Changes
- Tests only: engine (Mod 1 and Mod 2 per layer), ZDF filter slopes, Effects bay clicks.
- No product code changed.

Remaining rows:

| Row | Why |
|---|---|
| `M09-03` | The B3 soft clip is only in the opt-in processor stages; a default change needs firmware or LLE evidence |
| `M09-07` | Sixth piano type is labelled Layer: PR #1922 |
| `M10-04` | Clavinet switch combinations have no verified engine EQ |
| `M10-07` | Store location, memory protect: PR #1880; Live and Organize: Program chapter |
| `M10-08`, `M10-09`, `M10-10` | Waveform, category and algorithm selection: synth chapter |
| `M10-15` | LP+HP control: PR #1903 |
| `M10-16` | Arpeggiator Poly and Gate selectors: PR #1895 |
| `M10-17` | Mod envelope Release: PR #1887 |
| `M10-26` | No widget assigns a morph depth: Program chapter |

## Triage 2026-12-29

State at main `48c07c6b`: partial. M09 and M10 rows partial; M10-15/16/17 look stale.
