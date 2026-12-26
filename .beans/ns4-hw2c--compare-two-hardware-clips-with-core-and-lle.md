---
# ns4-hw2c
title: Compare the Piano-Strings and Fix You hardware clips with core and LLE
status: completed
type: task
priority: normal
created_at: 2026-12-26T04:00:00Z
updated_at: 2026-12-26T08:00:00Z
---

## Context
The owner supplied two `.ns4p` files with an mp3 of a real Stage 4 playing each.

## Higher Goal
Make the core sound like the instrument, with exact settings plus hardware audio as the reference.

## Acceptance Criteria
- [x] Both programs parsed and every relevant setting reported, with the libraries they need.
- [x] Notes, pedal and controller moves estimated; core and LLE renders compared with the recordings.
- [x] Causes looked for in the firmware research; no constant tuned.
- [x] Research note with derived numbers only and a list of fixes.

## Out of Scope
Editing piano, organ or effect sources; committing audio, programs or links.

## Summary of Changes
Added `docs/research/hw-clips-piano-strings-organ.md`. Main findings: the B3 key click burst is about 30 dB louder than the recording and the LLE; the piano key-up sample and the modelled pedal noise are not audible in the recording; sample unison and sample levels need a census.
