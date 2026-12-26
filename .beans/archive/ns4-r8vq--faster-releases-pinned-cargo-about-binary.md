---
# ns4-r8vq
title: 'Faster releases: pinned cargo-about binary'
status: completed
type: task
priority: normal
created_at: 2026-12-23T02:20:00Z
updated_at: 2026-12-26T03:00:00Z
---

## Context
Every release build job compiled `cargo-about` (115 to 160 s on v0.1.16) because its cache never hit.

## Higher Goal
Shorter time from tag push to published release.

## Acceptance Criteria
- [x] Release downloads the pinned upstream binary and verifies its sha256
- [x] Tests cover the digest check and the version pin
- [x] Release timings and proposals recorded in `docs/research/ci-speed.md`
- [x] A dry run or release shows the step on all three runners

## Out of Scope
PGO, CI triggers, runner size (proposals only).

## Summary of Changes
- `.github/workflows/release.yml` step `Install cargo-about (pinned binary)` (PR #1249); tests `tools/tests/test_release_cargo_about.py`; [RELEASING](../../docs/RELEASING.md), [ci-speed](../../docs/research/ci-speed.md).
- Release run 51598257343 (tag `v0.1.17`, 2026-12-24): the step and the license notice step succeeded on the Linux, Windows and macOS runners, and the release was published.
