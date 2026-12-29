---
# ns4-tlrg
title: 'Trace the native tail regression of the 2026-12-27 census rerun'
status: todo
type: task
priority: high
created_at: 2026-12-28T16:00:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-tg1t
---

**Context**: tail gaps over 10 dB rose from 16 to 86 programs between [census-2026-12-27.csv](../docs/research/data/census-2026-12-27.csv) and [census-2026-12-27b.csv](../docs/research/data/census-2026-12-27b.csv) (`df9a4ac2`), and from 34 to 129 with effects off. Over the 70 programs scored in both that are newly over 10 dB, the median native tail moves from +1.2 to -10.1 dB (native minus LLE columns `native_tail`, `oracle_tail`: native 1.15 to -10.1, oracle 0.95 to 1.9), so the change is on the native side. 68 of the 70 have a piano. `ns4-pw29` (LLE post stage regressions) does not cover this.

**Higher Goal**: know whether the native release got shorter than the firmware's, or a default change removed something audible.

**Acceptance Criteria**
- [ ] The commit between `3332c278` and `df9a4ac2` that shortens the native tail is named, with before and after renders (D1760, the piano key-up level back to opt-in, is a candidate and is not tested)
- [ ] Rerun with D1912 (piano key-up from the note's level, merged after `df9a4ac2`) and record what is left
- [ ] Fix ported if the firmware settles it, else the blocker recorded here

**Out of Scope**: default flips; tuning a constant.

## Triage 2026-12-29

State at main `48c07c6b`: not started. Bisect the native tail shortening.
