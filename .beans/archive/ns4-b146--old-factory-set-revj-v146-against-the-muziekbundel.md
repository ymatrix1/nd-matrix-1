---
# ns4-b146
title: Old factory set (RevJ v1.46) against the Muziekbundel video (OQ56)
status: completed
type: task
priority: normal
created_at: 2026-12-24T12:00:00Z
updated_at: 2026-12-24T18:00:00Z
---

## Context

A:41 `Bright Imperial` and A:45 `Hybrid Brass II` are on the OLED of `z0UQuhlwkWI` but not in the v1.66 factory restore (OQ56). The owner asked to download the old bank and compare.

## Higher Goal

Compare hardware recordings with the programs the keyboard in the recording actually played.

## Acceptance Criteria

- [x] RevJ v1.46 restore downloaded from the official host to a scratch directory, never committed
- [x] Video program names checked against v1.46 and v1.66
- [x] A:41 and A:45 compared field by field
- [x] Core and LLE renders against the recorded video numbers
- [x] `docs/research/bank-v146-video.md`, OQ56 and OQ21b updated

## Out of Scope

Constant tuning, default changes, downloading the video or its audio, committing vendor data.

## Summary of Changes

New research note. v1.46 carries all 77 program names of the video. OQ56 closed. OQ21b narrowed: the Grand Pad synth layer and effects are identical in both files, only the piano A sound differs.
