---
# ns4-4f1r
title: CCES-only follow-ups (trial ends)
status: completed
type: epic
priority: high
created_at: 2026-11-29T05:42:32Z
updated_at: 2026-12-24T00:00:00Z
---

**Context**: the CCES 2.12.1 trial is ending. Everything in this epic needs the CCES simulator or sources and cannot be repeated afterwards (fixtures committed so tests keep running, but no new measurements).

**Higher Goal**: promote ASSUMED model facts to VERIFIED with ADI's own tools before the trial expires.

**Acceptance Criteria**
- [x] every child bean is completed, scrapped (with the reason) or explicitly parked as 'needs hardware'

**Out of Scope**: anything that needs the board (oscillator, peripheral timing).

## Summary of Changes
Closed 2026-12-24: every child bean in `.beans/archive/` is completed; the only other child, `ns4-cdes` (draft), is parked as needs hardware.
