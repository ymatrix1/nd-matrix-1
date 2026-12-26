---
# ns4-vta1
title: Audit the VERIFIED provenance tags adversarially
status: completed
type: task
priority: normal
created_at: 2026-12-26T00:00:00Z
updated_at: 2026-12-26T00:00:00Z
---

## Context
The owner asked how we know the port did not get things wrong.

## Higher Goal
Provenance tags that can be trusted.

## Acceptance Criteria
- [x] Every VERIFIED tag line in `crates/nord-core/src` classified (held, retagged, wrong, not checkable)
- [x] Checks run with the local firmware images
- [x] Retags in comment and docs changes, wrong values fixed separately with firmware evidence

## Out of Scope
Files that open PRs touch.

## Summary of Changes
Result and open findings in `docs/research/verified-tag-audit.md`.
