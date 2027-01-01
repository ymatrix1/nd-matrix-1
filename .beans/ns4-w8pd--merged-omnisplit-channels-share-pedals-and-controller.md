---
# ns4-w8pd
title: 'OmniSplit: merged channels share one pedal and controller position'
status: draft
type: task
created_at: 2027-01-01T00:00:00Z
updated_at: 2027-01-01T00:00:00Z
---

## Context
Found while fixing ns4-m4oc. `OmniSplit` moves unlisted channels onto the Global channel. Sustain, sostenuto, soft pedal, pitch bend, aftertouch and mod wheel are positions, so the last message of any merged channel wins: a pedal up on one channel lifts another channel's sustain, and a bend centre resets another's bend. All Notes Off and All Sound Off from one merged channel release the keys of all of them. This predates D2143.

## Higher Goal
Decide whether merged parts should stay independent, or act as one keyboard as today.

## Acceptance Criteria
- [ ] Owner decides: keep one keyboard, or merge pedals per source (any source down = down).
- [ ] The choice is in `docs/specs/midi-and-control.md`, with tests if behaviour changes.

## Out of Scope
Per-note pitch bend (MPE).
