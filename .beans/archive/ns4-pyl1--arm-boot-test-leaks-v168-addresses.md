---
# ns4-pyl1
title: 'Tools: the v1.68 boot test rebinds the probe modules for every later test'
status: completed
type: bug
created_at: 2026-12-27T17:00:00Z
updated_at: 2026-12-27T17:00:00Z
---

## Context
With the v1.66 and v1.68 ARM images set, 13 Python tests fail in the full suite and pass alone. `test_v166_and_v168_boot_equal_final_state_and_boot_order` boots v1.68 in the test process, and `arm_layout.bind` leaves every `arm_*` module on v1.68 addresses.

## Higher Goal
Every data-gated check passes on `main` with its inputs.

## Acceptance Criteria
- [x] The full Python suite passes with both images, apart from checks whose data is absent
- [x] A test without firmware shows that the helper isolates a rebinding

## Out of Scope
Making `arm_layout.bind` reversible.

## Summary of Changes
Each of the two boots runs in a spawned interpreter.
