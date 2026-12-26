---
# ns4-c26r
title: 'Full factory census rerun against the LLE, 2026-12-26'
status: completed
type: task
priority: high
created_at: 2026-12-26T03:00:00Z
updated_at: 2026-12-26T12:00:00Z
parent: ns4-tg1t
---

**Context**: [audio-remaining](../../docs/research/audio-remaining.md) Follow-ups item 1: many native defaults and LLE paths changed since the census of 2026-12-24.

**Higher Goal**: Know how far the native core is from the LLE over the factory bank, and why.

**Acceptance Criteria**
- [x] Census over the 384 programs with `NS4_LLE_FX_FW_RATE=1` and `NS4_LLE_FX_FIR=1`.
- [x] Counts inside the threshold against the old numbers, ranked worst gaps, a cause per large gap with program counts.

**Out of Scope**: Code changes, default flips, a rerun on later `main`.

**Summary of Changes**: Section 5 of `docs/research/audio-remaining.md` and two derived CSVs. 84 of 374 comparisons inside the threshold (was 51 of 373); 76 large gaps, 55 closed by a switch, 7 by P table rows, 14 unknown.
