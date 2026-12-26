---
# ns4-kclk
title: 'Organ: no synthetic key click on the B3 processor stage'
status: completed
type: bug
priority: normal
created_at: 2026-12-26T05:00:00Z
updated_at: 2026-12-26T06:00:00Z
---

## Context
The opt-in firmware stage had the native noise burst added on top of it.

## Higher Goal
The firmware path sounds like the firmware.

## Acceptance Criteria
- [x] No burst while the stage is active, other paths unchanged
- [x] Unit test

## Out of Scope
The default path's click.

## Summary of Changes
`OrganLayer::synthetic_click_on()` (D1619).
