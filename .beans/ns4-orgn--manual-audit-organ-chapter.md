---
# ns4-orgn
title: 'Manual audit: Organ chapter (p.19-22)'
status: in-progress
type: task
priority: normal
created_at: 2026-12-27T15:40:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-mnga
---

## Context
Rows M19-* to M22-* of [manual-features.tsv](../docs/manual-features.tsv). Several were stale after PR 1820 (LED ladders). One `missing` row was drawbar Morph, one the Farfisa drawbar LEDs.

## Higher Goal
Every behaviour in the manual works and has a test (ns4-mnga).

## Acceptance Criteria
- [x] Drawbar Morph plays a program's stored depths, opt-in (`--organ-drawbar-morph`)
- [x] Vox plays the physical bars in Drawbar Live
- [x] Model-specific drawbar names; the eighth Vox bar is inactive; Farfisa ladders show the register switch
- [x] Stale rows cite a test
- [ ] Every remaining row below closed

## Out of Scope
Default sound changes without firmware validation. Panel assignment of drawbar Morph.

## Remaining rows

| Row | Why it is open |
|---|---|
| M19-03 | Needs an Organ section preset store; only whole programs are saved |
| M19-07 | Opt-in, law ASSUMED, no panel assignment |
| M19-08 | The firmware scanner is the default with an OS update file (D1827); the plugin and renders without the file keep the own model |
| M19-09, M19-11 | The faithful path is opt-in; a default flip needs firmware or LLE validation |
| M20-11, M20-19 | Names are below the bars; the panel print above the LEDs is not confirmed |
| M20-18, M21-05 | Shared vibrato on/off is opt-in |
| M20-20, M21-01, M21-03, M21-04 | Farfisa voices and vibrato need the opt-in processor and LFO |
| M21-02 | No Prog View drawbar display |
| M21-06 | Removing the Pipe key click changes the default sound and is not validated |
| M21-10 | The default B3 Bass path sums nine bars; dimming seven in the UI would be wrong until it does not |
| M21-12 | No separate live state for percussion and vibrato |
| M21-16 | Press-and-hold PRESET: PR 1833 rewrites the same block; add it after that merges |
| M21-18 | Chain swell behaviour is on by default (D1486); no hardware check |

## Summary of Changes
PR 1919: drawbar Morph opt-in (D1919), Vox Drawbar Live fix, model drawbar names and Farfisa ladders, ten matrix rows updated.

## Triage 2026-12-29

State at main `48c07c6b`: partial. Organ chapter rows partial.
