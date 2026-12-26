---
# ns4-pc4m
title: 'Percussion on a non-B3 organ model: check the firmware, port or record'
status: completed
type: task
priority: normal
created_at: 2026-12-24T14:00:00Z
updated_at: 2026-12-24T14:30:00Z
parent: ns4-tg1t
---

**Context**: The feature gap census lists `organ.percussion.other_model` as assumed (1 factory program): the engine plays percussion on every model that sums drawbars, the manual gives it to the B3 only.

**Higher Goal**: Native organ matches the firmware.

**Acceptance Criteria**
- [x] What the firmware does is measured on the ARM harness for every organ model, with a B3 control.
- [x] The one factory program with it is checked end to end on the LLE.
- [x] An opt-in ports the rule, default unchanged.

**Out of Scope**: default flip, the B3 processor words the edit writes on every model.

## Summary of Changes

`--percussion-b3-only on` (default off), `tools/arm_perc_models.py`, [organ-percussion-path](../../docs/research/organ-percussion-path.md) section 3.
