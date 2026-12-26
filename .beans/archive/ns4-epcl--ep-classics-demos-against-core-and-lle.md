---
# ns4-epcl
title: 'EP Classics demos against the core and the LLE'
status: completed
type: task
priority: normal
created_at: 2026-12-26T04:00:00Z
updated_at: 2026-12-26T06:00:00Z
parent: ns4-tg1t
---

**Context**: There is no hardware reference for the electric pianos. Nord publishes nine EP Classics demos and the bank that made them.

**Higher Goal**: Compare the piano path with the instrument (D331).

**Acceptance Criteria**
- [x] Demos and bundle downloaded outside the repository.
- [x] Settings, notes, core and LLE renders for all nine demos.
- [x] One research note with derived numbers and the list of fixes.

**Out of Scope**: Editing piano or effect source; changing any default or constant.

**Summary of Changes**: [ep-classics-demos](../docs/research/ep-classics-demos.md) and `data/ep-classics-demos.csv`. Main finding: the default firmware key-up level jumps 13 to 32 dB at release where the recordings do not.
