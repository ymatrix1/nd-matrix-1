---
# ns4-sk1p
title: 'Image-gated tests report every skip and can require the data'
status: completed
type: task
priority: high
created_at: 2026-12-26T21:27:44Z
updated_at: 2026-12-26T21:27:44Z
---

## Context
[verified-tag-audit](../docs/research/verified-tag-audit.md) s5: a test that needs a firmware image returns early and passes.

## Higher Goal
A VERIFIED tag is never false: a check that did not run must not look like a passed one.

## Acceptance Criteria
- [x] One shared helper prints a uniform SKIPPED line.
- [x] `NS4_REQUIRE_IMAGES=1` turns a skip into a failure.
- [x] One script runs the suite that way and lists what was skipped and why.
- [x] Count of checks CI never runs reported.

## Out of Scope
Tag text, values and test assertions; running the gated checks with images.

## Summary of Changes
`crates/nord-testskip`, `tools/testskip.py`, `tools/run_gated_tests.py`, skip paths in the tests.
