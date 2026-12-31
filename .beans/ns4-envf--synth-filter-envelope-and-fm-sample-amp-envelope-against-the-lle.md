---
# ns4-envf
title: Filter envelope depth and FM / SAMPLES amp envelope against the LLE
status: completed
type: task
priority: normal
created_at: 2026-12-30T17:00:00Z
updated_at: 2026-12-30T20:00:00Z
---

**Context**: the feature gap census lists the filter envelope amount (164 programs) and the amp envelope on FM and SAMPLES layers (141) as not proven.

**Higher Goal**: the native synth matches the firmware, LLE as oracle.

**Acceptance Criteria**
- [x] FM amp envelope read from the full machine
- [x] SAMPLES amp envelope compared with the full machine
- [x] Filter envelope law measured over the bank

**Out of Scope**: default flips (D2026), `tools/program_gap_synth.py` (edited by #1984).

## Summary of Changes

FM rows and test counts, [synth-amp-env-lle](../docs/research/synth-amp-env-lle.md), [synth-filter-env-amount-vs-lle](../docs/research/synth-filter-env-amount-vs-lle.md), two data files. Nothing to port.
