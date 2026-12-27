---
# ns4-c1qp
title: 'CI: keep only the newest pending main run'
status: completed
type: task
priority: high
created_at: 2026-12-26T22:30:00Z
updated_at: 2026-12-26T22:30:00Z
---

## Context
Every push to `main` started its own CI run; many merges in a day left more than 100 jobs queued behind the account's 20 concurrent jobs.

## Higher Goal
A result for the newest `main` within one queue pass.

## Acceptance Criteria
- [x] A started `main` run is never cancelled; only an older pending one is.
- [x] The changes of a cancelled run still select the macOS jobs.
- [x] A `v*` tag on a commit without a passed `main` run runs its jobs.

## Out of Scope
CodeQL default setup, the plan's job limit, runs already queued.

## Summary of Changes
Shared concurrency group for `main` pushes; `tools/ci_changes.py main` diffs from the newest ancestor with a successful `main` run.
