---
# ns4-syf2
title: 'LLE: two SY image tests fail since the port chain became the default'
status: completed
type: bug
created_at: 2026-12-27T15:00:00Z
updated_at: 2026-12-27T15:00:00Z
---

## Context
A data-gated run on `main` found two SY tests failing with images; a bisect names `ddb0b22c7` (#1870). That commit removed the staging fill and made the golden builder load the program's sample behind the external-port chain.

## Higher Goal
Every data-gated check passes on `main` with its inputs.

## Acceptance Criteria
- [x] Both tests pass with the images
- [x] No tolerance loosened

## Out of Scope
Product code. The shared `arm/sample.nsmp4` name that different tests fill with different samples.

## Summary of Changes
Test-only: the voice mask test feeds its own staging header; the chain test keeps the loaded flash and pins the traffic measured with it.
