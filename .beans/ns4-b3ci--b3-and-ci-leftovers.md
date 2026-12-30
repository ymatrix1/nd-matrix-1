---
# ns4-b3ci
title: 'B3 and CI leftovers: flaky VST3 test and spec wording'
status: todo
type: bug
priority: low
created_at: 2026-12-30T15:30:00Z
updated_at: 2026-12-30T15:30:00Z
---

## Context
A VST3 test fails intermittently on Windows (the session that saw it never opened a PR, and the test name must be found again in CI logs). A CodeRabbit note says ns4-b3sc and the spec wording do not separate the Python-model ARM check from the Rust one. The #1453 review also had an agreed spec note on the percussion row under held keys.

Found by a review of the cloud sessions before archiving them, at main `ed0aecf6f`.

## Higher Goal
CI is trustworthy and the spec says what was checked.

## Acceptance Criteria
- [ ] The flaky test is fixed or tracked by name
- [ ] The wording is corrected

## Out of Scope
Anything not named above.

## Summary of Changes
None yet.
