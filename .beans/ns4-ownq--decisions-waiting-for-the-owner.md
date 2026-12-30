---
# ns4-ownq
title: 'Waiting for the owner: decisions, accounts and recordings'
status: todo
type: task
priority: normal
created_at: 2026-12-27T03:30:00Z
updated_at: 2026-12-30T15:30:00Z
---

## Context
Items only the owner can settle. Listed here so they do not live only in a chat session.

## Higher Goal
No decision is lost between sessions.

## Acceptance Criteria
- [ ] `--synth-osc-stage-rate` (PR 1746): turn on by default or not; it adds aliasing
- [x] Filter drive and unipolar cutoff LFO: keep off or turn on, after the A/B pairs (settled by D1595)
- [x] PR 1743 (filter): explicit OK that accepts its loss on the 17 clips, or close it (merged with no default flip, D1743)
- [ ] D1761 (PR 1761, merged) was accepted under a relayed approval that does not name the change: confirm
- [x] Release v0.1.19 (tags need the owner) (published 2026-12-27)
- [ ] Apple developer account and the release secrets for macOS signing (PR 1823)
- [ ] `.npdl` pedal noise file (no public download)
- [ ] Keyboard-only recordings (rows marked K in [audio-remaining](../docs/research/audio-remaining.md))
- [ ] Legal and naming questions (`ns4-0s8y`, [LEGAL](../docs/LEGAL.md))
- [ ] CrossCore simulator runs that need the owner's PC
- [x] PR 1979: the B3 key click step is opt-in (`--b3-weight-step on`), so the default sound does not change (D1979; organ_b3 clip 6.13 to 6.99 dB with the step)
- [ ] PR 1763: are numbers derived from third-party video audio acceptable ([LEGAL](../docs/LEGAL.md) section 6), and refit the treble filter or not
- [ ] PR 1984 (synth pan): approve the sound change and decide the pan default
- [ ] PR 2036: should the CI job be green when only the 10 known factory-bank tests fail
- [ ] A/B item 08, piano FX1: distance to hardware 14.0 (A) against 2.7 (B), recommendation on (ns4-fg03)
- [x] A/B item 16, settled rates (PR 1949): do not merge, the firmware envelope tables stay the default (relayed, recorded on PR 1949, 2026-12-29)
- [ ] Controller profiles: start them under this rule or not: reuse only MIT, Apache, BSD or public-domain code with notices kept, never GPL or unlicensed
- [ ] Owner decisions still listed only in `ns4-sfup` (f32 reverb, harpsichord shift, Master Level and others): move them here

## Out of Scope
Anything a session can settle from firmware, LLE or recordings at hand.

## Summary of Changes

## Triage 2026-12-29

State at main `48c07c6b`: blocked: owner. osc-stage-rate, D1761, Apple account, .npdl file, recordings, legal and naming, CrossCore runs.
