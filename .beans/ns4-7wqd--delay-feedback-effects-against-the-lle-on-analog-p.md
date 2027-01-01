---
# ns4-7wqd
title: Delay feedback effects against the LLE on the Analog programs
status: todo
type: task
created_at: 2026-12-30T00:00:00Z
updated_at: 2026-12-30T00:00:00Z
---

## Context
`tools/lle_delay_analog.py` leaves six factory programs far from the LLE; five are delay feedback effects (`docs/research/fx-delay-analog.md` s5), and `Widthh` differs with the delay off.

## Higher Goal
Say whether the feedback effect ports match the firmware, organ unit first (`Vintage Vox J3`).

## Acceptance Criteria
- [ ] LFO phase aligned or a phase free metric, per effect type, against the LLE.
- [ ] The `Widthh` rack difference explained.

## Out of Scope
The Analog delay model itself.
