---
# ns4-fp2a
title: 'Research: split lead and split pad hardware recordings against core and LLE'
status: completed
type: task
created_at: 2026-12-26T04:00:00Z
updated_at: 2026-12-26T06:00:00Z
---

## Context

The owner supplied two program files, one synth preset and two mp3 recordings of a real Stage 4 playing the programs.

## Higher Goal

Use exact settings plus hardware audio to find where the core and the firmware path differ from the instrument.

## Acceptance Criteria

- [x] Every setting of the three files reported, with the sounds they need and whether the factory bank has them
- [x] Notes and controller moves estimated from the mp3, limits stated
- [x] Core and LLE renders compared; disagreements traced as far as the evidence goes
- [x] Research note with derived numbers only and the list of fixes

## Out of Scope

Synth and effect source changes (other open PRs own them), constant tuning, committing audio or program files.

## Summary of Changes

`docs/research/forum-lead-pad-hardware-vs-models.md` and `data/forum-lead-pad-settings.csv`. Main findings: the lead is wide only with stage unison, the core is darker than hardware and LLE on the LP12 layer (cause open), the default rotary lacks the recording's modulation.
