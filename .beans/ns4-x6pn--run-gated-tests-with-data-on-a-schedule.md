---
# ns4-x6pn
title: 'Data-gated tests run on a schedule and report what was skipped'
status: todo
type: task
priority: high
created_at: 2026-12-29T04:00:00Z
updated_at: 2026-12-29T04:00:00Z
---

## Context
CI has no firmware data: 521 Rust tests return early and are reported as passed, and 51 Python tests are skipped ([test-coverage-2026-12-29](../docs/research/test-coverage-2026-12-29.md)).

## Higher Goal
A check that did not run does not look like a passed one (bean `ns4-sk1p`).

## Acceptance Criteria
- [ ] CI prints the skip count (`NS4_SKIP_LOG`) in the job summary.
- [ ] A documented run on a machine with data (`tools/run_gated_tests.py`) happens before each release and its summary is recorded.
- [ ] One command builds `NS4_LLE_DIR` from the local update and factory files (per-test fixtures: `ns4-gx7f`).
- [ ] No firmware data is uploaded or cached on CI.
- [ ] `fw_values_arm::applying_the_sty_struct_fills_the_parameter_block_the_senders_read` and `sample_layer_gate::sy_key_is_driven_once_the_sample_is_bound_and_the_stand_ins_run` pass on a machine with data, or their cause is fixed (both failed on 2026-12-29 with locally built inputs; PR #2002 reports neither).

## Out of Scope
Committing firmware-derived fixtures (D20, D128).

## Summary of Changes

- D2036: `.github/workflows/firmware-gated.yml` runs the gated suites daily on `main` with the OS v1.66 update only and reports skip counts. Factory bank checks still skip, and the two `ns4-x6pn` failures stay open: they are on the job's expected list (D2036), run and print as failed, and do not turn it red.
