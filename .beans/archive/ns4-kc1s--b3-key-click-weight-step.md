---
# ns4-kc1s
title: 'B3 key click: the firmware weight step as an opt-in'
status: completed
type: task
priority: normal
created_at: 2026-12-28T15:00:00Z
updated_at: 2026-12-30T17:00:00Z
---

## Context
The synthetic B3 key click has no counterpart in the firmware, which writes weight words at a key event. The owner asked for that to be ported (D1979).

## Higher Goal
The B3 sounds like the hardware at a key event.

## Acceptance Criteria
- [x] `--b3-weight-step on` writes the B3 weights at once at a key event, with no noise; off by default (tests).
- [x] Default render equal to `main` (exact goldens, `render_hash`, 384 program sweep).
- [x] Same-note LLE comparison with a pass criterion (`tools/lle_b3_click.py`).

## Out of Scope
- A default flip: D2026 is not met (D1979).
- The ARM's contact delays on the weight path.

## Summary of Changes
- Opt-in weight step in `nord-core`, `--b3-weight-step`.
- `tools/lle_b3_click.py`, decision D1979, spec note.
