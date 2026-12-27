---
# ns4-sp56
title: 'Audio list: the 56 record pool of sample layers is already ported'
status: completed
type: task
priority: low
created_at: 2026-12-27T13:30:00Z
updated_at: 2026-12-27T13:30:00Z
---

## Context
[audio-remaining](../../docs/research/audio-remaining.md) listed the 56 voice pool of sample layers as open, citing [synth-voice-pool](../../docs/research/synth-voice-pool.md) s2.2. s2.4 of the same note corrected that reading (48 voices, 56 records), and D1689 ported it.

## Higher Goal
The open list names only open work.

## Acceptance Criteria
- [x] The port is on `main` and default, with `--legacy-synth-voice-pool` as the opt-out
- [x] The ARM run of s2.4 gives the same result again
- [x] The open list and rank 9 are corrected

## Out of Scope
The `ASSUMED` parts of s2.4 (cut fade, Unison change under held notes, Mono and Legato sample voices).

## Summary of Changes
Docs only.
