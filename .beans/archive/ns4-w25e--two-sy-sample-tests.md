---
# ns4-w25e
title: The two failing SY sample tests
status: completed
type: task
priority: normal
created_at: 2026-12-26T00:00:00Z
updated_at: 2026-12-26T00:00:00Z
---

## Context
Both failed with the v1.66 images (verified-tag-audit s4); CI has no images and cannot see it.

## Higher Goal
Gated tests that pass when they run.

## Acceptance Criteria
- [x] Both pass with NS4_LLE_DIR set
- [x] Causes recorded

## Out of Scope
A CI job with firmware images.

## Summary of Changes
Loop test models the ring filter state; flash test count 17 to 23, the flash and stand-in words still match.
