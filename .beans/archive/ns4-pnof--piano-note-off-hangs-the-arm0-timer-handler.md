---
# ns4-pnof
title: A piano note-off with --library fails the LLE engine with irq_unfinished
status: completed
type: bug
created_at: 2026-12-24T12:00:00Z
updated_at: 2026-12-24T12:00:00Z
---

**Context**
Since #1466 `lle_engine_run --library` fails at the note-off of a factory piano. The handler was abandoned before too: the kernel stayed at level 2 and later events were dropped, silently.

**Higher Goal**
The offline oracle runs piano programs and still fails on a broken run.

**Acceptance Criteria**
- [x] A handler waiting on the frozen tick word returns, counted and warned
- [x] A handler that never returns is still an error
- [x] Runs whose handlers return within the cap are bit identical
- [x] Test that fails without the change

**Out of Scope**
Counting the tick word in every handler; the rate of the modelled count.

**Summary of Changes**
`Machine::inject_irq` resumes with the word counting; `irq_time_resumed`; warning in `arm_faults.rs`; docs.
