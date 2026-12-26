---
# ns4-w25c
title: TD-26, one node wrapper for all tiers
status: completed
type: task
priority: normal
created_at: 2026-12-26T00:00:00Z
updated_at: 2026-12-26T00:00:00Z
---

## Context
tier_chips copied wrap_node and the SY and SMP node was not Send.

## Higher Goal
One place for the preset wiring.

## Acceptance Criteria
- [x] One wrapper and one chip boot
- [x] SY and SMP node is Send

## Out of Scope
Uop engines for SY and SMP.

## Summary of Changes
lle_system::wrap_parts and load::boot_chips.
