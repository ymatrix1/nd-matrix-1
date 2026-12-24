---
# ns4-pnsy
title: 'Modelled piano pedal noise from published methods, behind a switch'
status: completed
type: task
priority: normal
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context

The pedal noise in `piano.rs` is filtered white noise with constants chosen without a reference. The `.npdl` recording of the hardware is not available.

## Higher Goal

A better sounding mechanical pedal noise, built from published methods or permissively licensed code.

## Acceptance Criteria

- [x] Survey methods and open source with licences
- [x] New module with body resonances, down/up character, speed, variation, stereo; no allocation on the audio path; tests
- [x] Opt-in switch first; made the default at the owner's request (D1424)
- [x] WAVs old and new sent to the owner
- [x] Owner listened and liked the v2 renders (2026-12-24)
- [x] Owner asked for it to replace the old noise (2026-12-24)

## Out of Scope

The firmware trigger and the companion files (OQ91, ns4-pdnr).

## Summary of Changes

PR #1392 (D1392), then PR #1424 (D1424).

`piano/pedal_noise/`, made the default, spec section and `docs/research/piano-pedal-noise-synthesis.md`.
