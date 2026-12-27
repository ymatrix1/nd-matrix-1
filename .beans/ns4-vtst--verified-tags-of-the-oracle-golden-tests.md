---
# ns4-vtst
title: 'Give the oracle golden tests real VERIFIED checks'
status: completed
type: task
priority: normal
created_at: 2026-12-27T13:00:00Z
updated_at: 2026-12-27T13:00:00Z
---

## Context
`tools/verified-baseline.txt` listed five VERIFIED tags under `crates/nord-core/tests/` that name no check.

## Higher Goal
Every VERIFIED tag names a check that fails when the value changes and compares with firmware, LLE or a capture.

## Acceptance Criteria
- [x] The golden words are compared bit for bit with a `sharc-ref` run of the SY image
- [x] The test tolerance that no check can hold is retagged EMPIRICAL
- [x] The five baseline lines are deleted

## Out of Scope
The three baseline lines under `crates/nord-core/src/synth/`.

## Summary of Changes
New image-gated tests in `crates/nord-sharc/src/bin/sharc_ref/goldens.rs`; comments retagged or given check names.
