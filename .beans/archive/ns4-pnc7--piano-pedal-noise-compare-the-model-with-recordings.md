---
# ns4-pnc7
title: 'Piano pedal noise: compare the model with recordings'
status: completed
type: task
priority: normal
created_at: 2026-12-24T00:00:00Z
updated_at: 2026-12-24T00:00:00Z
---

## Context

The sustain pedal noise is a synthesis of our own, chosen by ear (D1424). The owner asked to search the Nord demos for an isolated pedal noise and to compare with the Salamander piano.

## Higher Goal

Know how far the model is from recorded pedals, with numbers.

## Acceptance Criteria

- [x] Search the Nord demos for an isolated pedal event
- [x] Measure model, Salamander and demo events with the same quantities
- [x] Offer a tuned voicing that stays opt-in, with A/B renders for the owner

## Out of Scope

Changing the default sound. Committing any audio.

## Summary of Changes

docs/research/piano-pedal-noise-compare.md; opt-in `--salamander-pedal-noise` voicing in piano/pedal_noise/voicing.rs. No usable pedal event in the demos.
